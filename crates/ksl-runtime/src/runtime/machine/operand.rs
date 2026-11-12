//! 操作数求值, 槽位读写, 捕获与线性模式匹配.

use std::collections::HashMap;
use std::sync::Arc;

use ksl_base::name::Name;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_plan::{FStrPart, Operand, PatternIr, VarRef};
use ksl_value::value::{Capture, DataFields, Env, FixCell, List, Value, data_value};

use super::LinearState;
use super::eval::closure_linear;
use crate::runtime::gc::GcRegistry;

/// 由全局环境取主函数捕获值; 缺失的绑定留空, 首次读取时报错.
pub(super) fn capture_values(globals: &Env, names: &[Name]) -> Arc<[Capture]> {
    names
        .iter()
        .map(|name| {
            globals
                .get(name)
                .cloned()
                .map_or(Capture::Missing(name.clone()), Capture::Value)
        })
        .collect()
}

/// 操作数求值结果: 借用槽位或捕获中的值, 常量与复合操作数持有临时值.
pub(super) enum OperandRef<'a> {
    Ref(&'a Value),
    Owned(Value),
}

impl OperandRef<'_> {
    pub(super) fn get(&self) -> &Value {
        match self {
            Self::Ref(value) => value,
            Self::Owned(value) => value,
        }
    }

    pub(super) fn into_value(self) -> Value {
        match self {
            Self::Ref(value) => value.clone(),
            Self::Owned(value) => value,
        }
    }
}

/// 求值一个操作数; 槽位与捕获只借用.
pub(super) fn eval_ref<'a>(
    operand: &'a Operand,
    state: &'a LinearState,
    gc: &GcRegistry,
) -> Result<OperandRef<'a>, Error> {
    match operand {
        Operand::Var(VarRef::Local(slot)) => state
            .locals
            .get(*slot as usize)
            .map(OperandRef::Ref)
            .ok_or_else(|| Error::internal("槽位越界")),
        Operand::Var(VarRef::Capture(index)) => {
            let capture = state
                .captures
                .get(*index as usize)
                .ok_or_else(|| Error::internal("捕获下标越界"))?;
            capture
                .get_ref()
                .map(OperandRef::Ref)
                .ok_or_else(|| Error::internal("捕获尚未绑定"))
        },
        Operand::I64(value) => Ok(OperandRef::Owned(Value::I64(*value))),
        Operand::I32(value) => Ok(OperandRef::Owned(Value::I32(*value))),
        Operand::U8(value) => Ok(OperandRef::Owned(Value::U8(*value))),
        Operand::U32(value) => Ok(OperandRef::Owned(Value::U32(*value))),
        Operand::U64(value) => Ok(OperandRef::Owned(Value::U64(*value))),
        Operand::F32(value) => Ok(OperandRef::Owned(Value::F32(*value))),
        Operand::F64(value) => Ok(OperandRef::Owned(Value::F64(*value))),
        Operand::Char(value) => Ok(OperandRef::Owned(Value::Char(*value))),
        Operand::Bool(value) => Ok(OperandRef::Owned(Value::Bool(*value))),
        Operand::Nil => Ok(OperandRef::Owned(Value::Nil)),
        _ => Ok(OperandRef::Owned(eval_operand(operand, state, gc)?)),
    }
}

pub(super) fn eval_values(
    operands: &[Operand],
    state: &LinearState,
    gc: &GcRegistry,
) -> Result<Vec<Value>, Error> {
    let mut values = Vec::with_capacity(operands.len());
    eval_into(operands, state, gc, &mut values)?;
    Ok(values)
}

/// 把一组操作数求值到已有缓冲; 缓冲由调用方负责回收.
#[inline]
pub(super) fn eval_into(
    operands: &[Operand],
    state: &LinearState,
    gc: &GcRegistry,
    values: &mut Vec<Value>,
) -> Result<(), Error> {
    for operand in operands {
        values.push(eval_operand(operand, state, gc)?);
    }
    Ok(())
}

/// 读取槽位值; 线性化保证读取前已绑定, 调试构建校验该不变量.
#[inline]
pub(super) fn local_value(state: &LinearState, slot: u32) -> Value {
    #[cfg(debug_assertions)]
    debug_assert!(
        state.defined.get(slot as usize).copied().unwrap_or(false),
        "槽位 {slot} 尚未绑定"
    );
    state.locals[slot as usize].clone()
}

/// 写入槽位值并更新调试构建的绑定标记.
#[inline]
pub(super) fn set_local(state: &mut LinearState, slot: u32, value: Value) {
    state.locals[slot as usize] = value;
    #[cfg(debug_assertions)]
    {
        state.defined[slot as usize] = true;
    }
}

/// 清空已结束生命周期的槽位; 调试构建同时撤销绑定标记.
#[inline]
pub(super) fn clear_local(state: &mut LinearState, slot: u32) {
    state.locals[slot as usize] = Value::Nil;
    #[cfg(debug_assertions)]
    {
        state.defined[slot as usize] = false;
    }
}

pub(super) fn eval_captures(
    operands: &[Operand],
    state: &LinearState,
    gc: &GcRegistry,
    fixes: Option<&HashMap<u32, FixCell>>,
) -> Result<Vec<Capture>, Error> {
    operands
        .iter()
        .map(|operand| eval_capture(operand, state, gc, fixes))
        .collect()
}

/// 求值闭包捕获; 递归组内的槽位共享写一次单元, 其余按值捕获.
pub(super) fn eval_capture(
    operand: &Operand,
    state: &LinearState,
    gc: &GcRegistry,
    fixes: Option<&HashMap<u32, FixCell>>,
) -> Result<Capture, Error> {
    match operand {
        Operand::Var(VarRef::Local(slot)) => {
            if let Some(cell) = fixes.and_then(|fixes| fixes.get(slot)) {
                return Ok(Capture::Fix(Arc::clone(cell)));
            }
            Ok(Capture::Value(local_value(state, *slot)))
        },
        Operand::Var(VarRef::Capture(index)) => state
            .captures
            .get(*index as usize)
            .cloned()
            .ok_or_else(|| Error::internal(format!("捕获 {index} 不存在"))),
        _ => Ok(Capture::Value(eval_operand(operand, state, gc)?)),
    }
}

pub(super) fn eval_operand(
    operand: &Operand,
    state: &LinearState,
    gc: &GcRegistry,
) -> Result<Value, Error> {
    match operand {
        Operand::I64(value) => Ok(Value::I64(*value)),
        Operand::I32(value) => Ok(Value::I32(*value)),
        Operand::U8(value) => Ok(Value::U8(*value)),
        Operand::U32(value) => Ok(Value::U32(*value)),
        Operand::U64(value) => Ok(Value::U64(*value)),
        Operand::F32(value) => Ok(Value::F32(*value)),
        Operand::F64(value) => Ok(Value::F64(*value)),
        Operand::Char(value) => Ok(Value::Char(*value)),
        Operand::Str(value) => Ok(Value::Str(value.clone())),
        Operand::Bool(value) => Ok(Value::Bool(*value)),
        Operand::Nil => Ok(Value::Nil),
        Operand::Builtin(id) => Ok(Value::Builtin(*id)),
        Operand::Var(VarRef::Local(slot)) => Ok(local_value(state, *slot)),
        Operand::Var(VarRef::Capture(index)) => {
            let capture = state
                .captures
                .get(*index as usize)
                .ok_or_else(|| Error::internal(format!("捕获 {index} 不存在")))?;
            capture.get().ok_or_else(|| match capture {
                Capture::Missing(name) => Error::internal(format!("全局名字 {name} 未绑定")),
                Capture::Value(_) | Capture::Fix(_) => {
                    Error::internal(format!("捕获 {index} 尚未绑定"))
                },
            })
        },
        Operand::Var(VarRef::Id(var)) => {
            Err(Error::internal(format!("线性 IR 未完成解析: {var}")))
        },
        Operand::Var(VarRef::Free(name)) => {
            Err(Error::internal(format!("线性 IR 未完成解析: {name}")))
        },
        Operand::Func(func) => {
            let function = state
                .functions
                .get(&func.name)
                .cloned()
                .ok_or_else(|| Error::internal(format!("线性函数未注册: {}", func.name)))?;
            let captures = eval_captures(&func.captures, state, gc, None)?;
            Ok(closure_linear(&state.functions, &function, captures.into(), gc))
        },
        Operand::List(list) => {
            let values: Vec<Value> = list
                .items
                .iter()
                .map(|item| eval_operand(item, state, gc))
                .collect::<Result<_, _>>()?;
            let list = List::from_values_typed(&list.elem, values)
                .ok_or_else(|| Error::internal("列表元素与静态类型不符"))?;
            Ok(Value::List(Arc::new(list)))
        },
        Operand::Pair { first, second, .. } => Ok(Value::Pair(Arc::new((
            eval_operand(first, state, gc)?,
            eval_operand(second, state, gc)?,
        )))),
        Operand::Data(data) => {
            let fields = match data.fields.as_slice() {
                [] => DataFields::Zero,
                [field] => DataFields::One([eval_operand(field, state, gc)?]),
                [first, second] => DataFields::Two([
                    eval_operand(first, state, gc)?,
                    eval_operand(second, state, gc)?,
                ]),
                fields => {
                    let mut values = Vec::with_capacity(fields.len());
                    for field in fields {
                        values.push(eval_operand(field, state, gc)?);
                    }
                    DataFields::Many(values.into_boxed_slice())
                },
            };
            Ok(data_value(data.ty.clone(), data.variant.clone(), fields))
        },
        Operand::FStr(parts) => {
            let mut text = String::new();
            for part in parts {
                match part {
                    FStrPart::Text(piece) => text.push_str(piece),
                    FStrPart::Interp { value, spec } => {
                        let value = eval_operand(value, state, gc)?;
                        text.push_str(&ksl_value::fmtstr::format_value(
                            &value,
                            spec.as_deref(),
                        )?);
                    },
                }
            }
            Ok(Value::Str(text.into()))
        },
    }
}

/// 线性模式的匹配结果写入参数缓冲, 丢弃字段也占一个参数槽.
pub(super) fn match_linear(pattern: &PatternIr, value: &Value, bound: &mut Vec<Value>) -> bool {
    match pattern {
        PatternIr::Wildcard => true,
        PatternIr::Variant {
            qualifier,
            name,
            fields,
        } => {
            let Value::Data(data) = value else {
                return false;
            };
            if data.variant != *name {
                return false;
            }
            if let Some(qualifier) = qualifier
                && data.ty != *qualifier
            {
                return false;
            }
            if data.fields.len() != fields.len() {
                return false;
            }
            bound.extend(data.fields.iter().cloned());
            true
        },
    }
}
