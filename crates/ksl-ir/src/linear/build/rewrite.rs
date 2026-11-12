//! 线性化后的边参数插入, 变量解析与基本块组装.

use std::collections::{HashMap, HashSet};

use ksl_base::name::Name;
use ksl_base::types::Type;

use super::RawBlock;
use super::analysis::{
    append_edge_args, block_successors, block_uses, liveness, rewrite_instr, rewrite_term,
    shift_slots,
};
use crate::cps::{Binder, Binding, PatternIr};
use crate::linear::model::{Block, Terminator, VarId};

/// 按活跃变量为每个块插入额外参数, 并返回边参数与变量到槽位的映射.
pub(super) fn insert_edge_params(
    raw: &mut [RawBlock],
    terms: &[Terminator],
    var_binder: &HashMap<VarId, Binder>,
) -> (Vec<Vec<VarId>>, Vec<HashMap<VarId, u32>>) {
    let uses: Vec<HashSet<VarId>> = raw
        .iter()
        .zip(terms)
        .map(|(block, term)| block_uses(&block.instrs, term))
        .collect();
    let defs: Vec<HashSet<VarId>> = raw
        .iter()
        .map(|block| block.slot_vars.iter().copied().collect())
        .collect();
    let succs = block_successors(terms);
    let live_in = liveness(&uses, &defs, &succs);

    let mut extra_by_block = Vec::with_capacity(raw.len());
    let mut local_maps = Vec::with_capacity(raw.len());
    for (index, block) in raw.iter_mut().enumerate() {
        let mut extra: Vec<VarId> = live_in[index]
            .iter()
            .copied()
            .filter(|var| !defs[index].contains(var))
            .collect();
        extra.sort_unstable();
        let added = u32::try_from(extra.len()).expect("参数数量超出 u32");
        if added > 0 {
            shift_slots(&mut block.instrs, added);
            let insert_at = block.param_count;
            let binders: Vec<Binder> =
                extra.iter().map(|var| var_binder[var].clone()).collect();
            block.slots.splice(insert_at..insert_at, binders);
            block
                .slot_vars
                .splice(insert_at..insert_at, extra.iter().copied());
            block.param_count += extra.len();
        }
        let mut map = HashMap::with_capacity(block.slot_vars.len());
        for (slot, var) in block.slot_vars.iter().enumerate() {
            map.insert(*var, u32::try_from(slot).expect("槽位数量超出 u32"));
        }
        local_maps.push(map);
        extra_by_block.push(extra);
    }
    (extra_by_block, local_maps)
}

/// 自由变量名到闭包捕获下标的映射.
pub(super) fn free_indices(free_vars: &[Name]) -> HashMap<Name, u32> {
    free_vars
        .iter()
        .enumerate()
        .map(|(index, name)| {
            (
                name.clone(),
                u32::try_from(index).expect("自由变量数量超出 u32"),
            )
        })
        .collect()
}

/// 解析槽位与变量引用, 补上边参数, 组装最终基本块.
pub(super) fn rewrite_blocks(
    raw: Vec<RawBlock>,
    terms: Vec<Terminator>,
    extra_by_block: &[Vec<VarId>],
    local_maps: &[HashMap<VarId, u32>],
    free_index: &HashMap<Name, u32>,
) -> Vec<Block> {
    let mut blocks = Vec::with_capacity(raw.len());
    for (index, (mut block, mut term)) in raw.into_iter().zip(terms).enumerate() {
        let local = &local_maps[index];
        for instr in &mut block.instrs {
            rewrite_instr(instr, local, free_index);
        }
        rewrite_term(&mut term, local, free_index);
        append_edge_args(&mut term, index, extra_by_block, local_maps);
        blocks.push(Block {
            id: block.id,
            slots: block.slots,
            param_count: block.param_count,
            instrs: block.instrs,
            term,
        });
    }
    blocks
}

pub(super) fn pattern_params(pattern: &PatternIr) -> Vec<Binder> {
    let PatternIr::Variant { fields, .. } = pattern else {
        return Vec::new();
    };
    fields
        .iter()
        .map(|field| {
            field.clone().unwrap_or(Binder {
                target: Binding::Discard,
                ty: Type::Nil,
            })
        })
        .collect()
}
