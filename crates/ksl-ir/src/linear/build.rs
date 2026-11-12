//! 把 CPS 树线性化为基本块, 并完成闭包转换与槽位分配.

use std::collections::{HashMap, HashSet};

use ksl_base::name::Name;
use ksl_base::source::Span;
use ksl_base::types::Type;

use super::dead;
use super::model::{
    BlockId, FStrPart, Function, Instr, Module, Operand, RecBinding, Terminator, VarId, VarRef,
    scalar_binary,
};
use crate::atom::{DataAtom, FuncAtom, ListAtom};
use crate::cps::{
    Binder, Binding, ContId, Cps, FStrPartIr, Function as IrFunction, Module as IrModule,
    Value, VarKey,
};

mod analysis;
mod rewrite;
mod specialize;
mod walk;

use analysis::validate_edges;
use rewrite::{free_indices, insert_edge_params, rewrite_blocks};
use specialize::specialize_prims;

/// 把 CPS 树模块线性化.
#[must_use]
pub fn linearize(module: &IrModule) -> Module {
    // 函数按后序登记: 被嵌套的函数总在包含它的函数之前,
    // 线性化当前函数时其引用函数的自由变量已收集.
    let mut free = HashMap::new();
    let mut functions = Vec::with_capacity(module.functions.len());
    for function in &module.functions {
        let linear = linearize_function(function, &free);
        free.insert(function.name.clone(), linear.free_vars.clone());
        functions.push(linear);
    }
    let main = linearize_function(&module.main, &free);
    let entry = module
        .entry
        .as_ref()
        .map(|entry| linearize_function(entry, &free));
    Module {
        data: module.data.clone(),
        functions,
        main,
        entry,
    }
}

fn linearize_function(function: &IrFunction, free: &HashMap<Name, Vec<Name>>) -> Function {
    let mut builder = Builder::new(free);
    let mut scope = Scope::new();
    let entry = builder.new_block(&function.params, &mut scope);
    builder.linearize(&function.body, entry, &scope);
    let mut function = builder.finish(function, entry);
    dead::annotate_dead_slots(&mut function.blocks);
    specialize_prims(&mut function.blocks);
    function
}

/// 当前可见绑定; 解析前只记录函数内变量身份.
#[derive(Clone, Copy)]
struct Visible {
    var: VarId,
}

/// 变量键到可见绑定的映射.
///
/// 每个 `@Let` 都会派生新作用域.
/// 持久化映射使 `clone` 保持 O(1).
type Scope = imbl::HashMap<VarKey, Visible>;

struct RawBlock {
    id: BlockId,
    slots: Vec<Binder>,
    /// 与槽位一一对应的变量身份; 用于活跃变量分析.
    slot_vars: Vec<VarId>,
    /// 解析前由边结构直接提供的参数个数.
    predefined: usize,
    param_count: usize,
    instrs: Vec<Instr>,
    term: Option<Terminator>,
}

/// 待线性化的 CPS 节点与目标基本块.
///
/// 分支与续延体作为独立任务处理.
/// 单链任务在循环内一直推进到终止指令, 长语句序列与长续延链不会加深调用栈.
struct Task<'ir> {
    cps: &'ir Cps,
    block: BlockId,
    scope: Scope,
}

/// 线性化当前节点的上下文: 输出块, 可见绑定与待处理任务.
struct Node<'ir, 'a> {
    block: BlockId,
    scope: &'a Scope,
    pending: &'a mut Vec<Task<'ir>>,
}

struct Builder<'a> {
    /// 已线性化函数的自由变量表; 被引用函数总在当前函数之前登记.
    free: &'a HashMap<Name, Vec<Name>>,
    /// 当前函数的自由变量, 按首次出现顺序.
    free_vars: Vec<Name>,
    free_seen: HashSet<Name>,
    blocks: Vec<RawBlock>,
    next_var: u32,
    var_binder: HashMap<VarId, Binder>,
    cont_blocks: HashMap<ContId, BlockId>,
}

impl<'a> Builder<'a> {
    fn new(free: &'a HashMap<Name, Vec<Name>>) -> Self {
        Self {
            free,
            free_vars: Vec::new(),
            free_seen: HashSet::new(),
            blocks: Vec::new(),
            next_var: 0,
            var_binder: HashMap::new(),
            cont_blocks: HashMap::new(),
        }
    }

    fn fresh_var(&mut self, binder: &Binder) -> VarId {
        let id = VarId::from_index(self.next_var);
        self.next_var += 1;
        self.var_binder.insert(id, binder.clone());
        id
    }

    fn new_block(&mut self, params: &[Binder], scope: &mut Scope) -> BlockId {
        let id =
            BlockId::from_index(u32::try_from(self.blocks.len()).expect("基本块数量超出 u32"));
        let mut slot_vars = Vec::with_capacity(params.len());
        for binder in params {
            let var = self.fresh_var(binder);
            slot_vars.push(var);
            if let Some(key) = Option::<VarKey>::from(binder.target.clone()) {
                scope.insert(key, Visible { var });
            }
        }
        self.blocks.push(RawBlock {
            id,
            slots: params.to_vec(),
            slot_vars,
            predefined: params.len(),
            param_count: params.len(),
            instrs: Vec::new(),
            term: None,
        });
        id
    }

    fn emit(&mut self, block: BlockId, instr: Instr) {
        self.blocks[block.index() as usize].instrs.push(instr);
    }

    /// 发出内置调用; 可特化的标量二元运算直接成为标量指令.
    fn emit_builtin(
        &mut self,
        block: BlockId,
        slot: u32,
        callee: ksl_catalog::builtin::BuiltinId,
        args: Vec<Operand>,
        span: Span,
    ) {
        if let Some((ty, op)) = scalar_binary(callee) {
            let mut operands = args.into_iter();
            let a = operands.next().expect("标量运算缺少左实参");
            let b = operands.next().expect("标量运算缺少右实参");
            debug_assert!(operands.next().is_none(), "标量运算实参过多");
            self.emit(
                block,
                Instr::Scalar {
                    slot,
                    ty,
                    op,
                    a,
                    b,
                    span,
                },
            );
        } else {
            self.emit(
                block,
                Instr::Builtin {
                    slot,
                    callee,
                    args,
                    span,
                },
            );
        }
    }

    fn finish_block(&mut self, block: BlockId, term: Terminator) {
        let raw = &mut self.blocks[block.index() as usize];
        debug_assert!(raw.term.is_none(), "基本块被重复终止");
        raw.term = Some(term);
    }

    /// 分配一个局部槽位; `scope` 更新后, 后续正文可见该名字.
    fn alloc_local(&mut self, block: BlockId, binder: &Binder, scope: &mut Scope) -> u32 {
        let var = self.fresh_var(binder);
        let raw = &mut self.blocks[block.index() as usize];
        let slot = u32::try_from(raw.slots.len()).expect("槽位数量超出 u32");
        raw.slots.push(binder.clone());
        raw.slot_vars.push(var);
        if let Some(key) = Option::<VarKey>::from(binder.target.clone()) {
            scope.insert(key, Visible { var });
        }
        slot
    }

    fn operands(&mut self, values: &[Value], block: BlockId, scope: &Scope) -> Vec<Operand> {
        values
            .iter()
            .map(|value| self.operand(value, block, scope))
            .collect()
    }

    fn operand(&mut self, value: &Value, block: BlockId, scope: &Scope) -> Operand {
        match value {
            Value::I64(value) => Operand::I64(*value),
            Value::I32(value) => Operand::I32(*value),
            Value::U8(value) => Operand::U8(*value),
            Value::U32(value) => Operand::U32(*value),
            Value::U64(value) => Operand::U64(*value),
            Value::F32(value) => Operand::F32(*value),
            Value::F64(value) => Operand::F64(*value),
            Value::Char(value) => Operand::Char(*value),
            Value::Str(value) => Operand::Str(value.clone()),
            Value::Bool(value) => Operand::Bool(*value),
            Value::Nil => Operand::Nil,
            Value::Builtin(id) => Operand::Builtin(*id),
            Value::Var(name) => self.var_ref(VarKey::Named(name.clone()), scope),
            Value::Temp(id) => self.var_ref(VarKey::Temp(*id), scope),
            Value::Func(name) => {
                let captures = self.captures(name, scope);
                Operand::Func(Box::new(FuncAtom {
                    name: name.clone(),
                    captures,
                }))
            },
            Value::List(list) => Operand::List(Box::new(ListAtom {
                elem: list.elem.clone(),
                items: self.operands(&list.items, block, scope),
            })),
            Value::Pair { first, second } => Operand::Pair {
                first: Box::new(self.operand(first, block, scope)),
                second: Box::new(self.operand(second, block, scope)),
            },
            Value::Data(data) => Operand::Data(Box::new(DataAtom {
                ty: data.ty.clone(),
                variant: data.variant.clone(),
                fields: self.operands(&data.fields, block, scope),
            })),
            Value::FStr(parts) => Operand::FStr(
                parts
                    .iter()
                    .map(|part| match part {
                        FStrPartIr::Text(text) => FStrPart::Text(text.clone()),
                        FStrPartIr::Interp { value, spec } => FStrPart::Interp {
                            value: self.operand(value, block, scope),
                            spec: spec.clone(),
                        },
                    })
                    .collect(),
            ),
        }
    }

    fn var_ref(&mut self, key: VarKey, scope: &Scope) -> Operand {
        if let Some(visible) = scope.get(&key) {
            return Operand::Var(VarRef::Id(visible.var));
        }
        match key {
            VarKey::Named(name) => {
                if let Some(id) = ksl_catalog::builtin::id(&name) {
                    Operand::Builtin(id)
                } else {
                    self.add_free(name.clone());
                    Operand::Var(VarRef::Free(Box::new(name)))
                }
            },
            VarKey::Temp(id) => panic!("线性化不变量: 未绑定的临时值 {id}"),
        }
    }

    /// 记录当前函数引用到的外部名字; 顺序与捕获下标一致.
    fn add_free(&mut self, name: Name) {
        if self.free_seen.insert(name.clone()) {
            self.free_vars.push(name);
        }
    }

    fn captures(&mut self, function: &Name, scope: &Scope) -> Vec<Operand> {
        let names = self
            .free
            .get(function)
            .cloned()
            .unwrap_or_else(|| panic!("线性化不变量: 函数 {function} 的自由变量尚未分析"));
        names
            .iter()
            .map(|name| self.var_ref(VarKey::Named(name.clone()), scope))
            .collect()
    }

    fn rec_bindings(
        &mut self,
        bindings: &[(Name, Name)],
        block: BlockId,
        scope: &mut Scope,
    ) -> Vec<RecBinding> {
        let mut slots = Vec::with_capacity(bindings.len());
        for (name, _) in bindings {
            let binder = Binder {
                target: Binding::Named(name.clone()),
                ty: Type::Nil,
            };
            let slot = self.alloc_local(block, &binder, scope);
            slots.push(slot);
        }
        bindings
            .iter()
            .zip(slots)
            .map(|((name, function), slot)| RecBinding {
                name: name.clone(),
                slot,
                function: function.clone(),
                captures: self.captures(function, scope),
            })
            .collect()
    }

    fn finish(self, function: &IrFunction, entry: BlockId) -> Function {
        let Builder {
            blocks,
            var_binder,
            free_vars,
            ..
        } = self;
        let mut raw = blocks;
        let terms: Vec<Terminator> = raw
            .iter_mut()
            .map(|block| block.term.take().expect("基本块缺少终止指令"))
            .collect();
        let (extra_by_block, local_maps) = insert_edge_params(&mut raw, &terms, &var_binder);
        let free_index = free_indices(&free_vars);
        let predefined: Vec<usize> = raw.iter().map(|block| block.predefined).collect();
        let blocks = rewrite_blocks(raw, terms, &extra_by_block, &local_maps, &free_index);
        validate_edges(&blocks, &predefined);

        Function {
            name: function.name.clone(),
            params: function.params.clone(),
            free_vars,
            ret: function.ret.clone(),
            blocks,
            entry,
            display_name: function.display_name.clone(),
        }
    }
}
