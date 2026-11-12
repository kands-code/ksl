//! 同步原语的专用指令改写.

use ksl_base::types::Type;
use ksl_catalog::ops::{DictOpKind, ListOpKind, SetOpKind};
use ksl_plan::{Instr, Operand, VarRef};

use crate::cps::PrimOp;
use crate::linear::model::Block;

/// 把高频同步原语改写为实参内联的专用指令.
///
/// 需要原地修改容器的操作只在其槽位已标记为结束后不再读取, 且其余结束槽位都是标量时特化;
/// 取走的槽位在指令执行时清空, 容器保持唯一.
pub(super) fn specialize_prims(blocks: &mut [Block]) {
    for block in blocks {
        let slots: Vec<bool> = block
            .slots
            .iter()
            .map(|binder| is_scalar_type(&binder.ty))
            .collect();
        for instr in &mut block.instrs {
            let Instr::Prim { dead, .. } = instr else {
                continue;
            };
            let dead = dead.clone();
            if let Some(replacement) = specialized_prim(instr, &dead, &slots) {
                *instr = replacement;
            }
        }
    }
}

/// 把匹配的同步原语改写为专用指令.
fn specialized_prim(instr: &Instr, dead: &[u32], scalar: &[bool]) -> Option<Instr> {
    let Instr::Prim {
        slot,
        op,
        args,
        span,
        ..
    } = instr
    else {
        return None;
    };
    match (op, args.as_slice()) {
        (PrimOp::List(ListOpKind::Get), [list, index]) => Some(Instr::ListGet {
            slot: *slot,
            list: list.clone(),
            index: index.clone(),
            span: *span,
        }),
        (PrimOp::List(ListOpKind::Append), [list, value]) => movable_slot(list, dead, scalar)
            .map(|list_slot| Instr::ListAppend {
                slot: *slot,
                list_slot,
                value: value.clone(),
                span: *span,
            }),
        (PrimOp::Dict(DictOpKind::Get), [dict, key, default]) => Some(Instr::DictGet {
            slot: *slot,
            dict: dict.clone(),
            key: key.clone(),
            default: default.clone(),
            span: *span,
        }),
        (PrimOp::Dict(DictOpKind::Put), [dict, key, value]) => movable_slot(dict, dead, scalar)
            .map(|dict_slot| Instr::DictPut {
                slot: *slot,
                dict_slot,
                key: key.clone(),
                value: value.clone(),
                span: *span,
            }),
        (PrimOp::Dict(DictOpKind::Lookup), [dict, key]) => Some(Instr::DictLookup {
            slot: *slot,
            dict: dict.clone(),
            key: key.clone(),
            span: *span,
        }),
        (PrimOp::Set(SetOpKind::Has), [set, key]) => Some(Instr::SetHas {
            slot: *slot,
            set: set.clone(),
            key: key.clone(),
            span: *span,
        }),
        _ => None,
    }
}

/// 容器实参槽位可被取走时返回槽位编号.
///
/// 槽位必须是局部槽位并出现在结束槽位表中; 其余结束槽位必须是标量, 否则保留通用原语.
fn movable_slot(operand: &Operand, dead: &[u32], scalar: &[bool]) -> Option<u32> {
    let operand = match operand {
        Operand::Var(VarRef::Local(slot)) => *slot,
        _ => return None,
    };
    if !dead.contains(&operand) {
        return None;
    }
    let others_scalar = dead
        .iter()
        .all(|slot| *slot == operand || scalar.get(*slot as usize).copied().unwrap_or(false));
    others_scalar.then_some(operand)
}

fn is_scalar_type(ty: &Type) -> bool {
    matches!(
        ty,
        Type::I64
            | Type::I32
            | Type::U8
            | Type::U32
            | Type::U64
            | Type::F32
            | Type::F64
            | Type::Char
            | Type::Bool
    )
}
