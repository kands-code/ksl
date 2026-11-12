//! 高频原语的专用指令实现.
//!
//! 直接借用或取走槽位值, 不建实参数组, 不经过通用原语分派.
//! 需要原地修改容器的指令在线性化时已确认槽位此后不再读取, 执行时清空槽位并取走容器.
//! 具体操作复用列表与容器原语的共享实现.

use ksl_base::source::Span;
use ksl_diagnostics::error::RuntimeError as Error;
use ksl_plan::{Instr, Operand};
use ksl_value::value::{Value, option_none, option_some};

use super::super::LinearState;
use super::super::collection::{
    dict_get_entry as lookup_dict_entry, dict_put_value, key_of, set_contains,
};
use super::super::list::{append_list_value, get_list_value};
use super::super::operand::{eval_ref, set_local};
use super::super::prim::count_from_value;
use crate::runtime::gc::GcRegistry;

/// 列表下标读取.
pub(super) fn list_get(
    state: &LinearState,
    gc: &GcRegistry,
    list: &Operand,
    index: &Operand,
    span: Span,
) -> Result<Value, Error> {
    let list_value = eval_ref(list, state, gc)?;
    let Value::List(list) = list_value.get() else {
        return Err(Error::internal("List 操作的实参不是 List"));
    };
    let index_value = eval_ref(index, state, gc)?;
    let index = count_from_value(index_value.get(), span)?;
    get_list_value(list, index, span)
}

/// 列表末尾追加; 取走列表槽位后原地修改.
pub(super) fn list_append(
    state: &mut LinearState,
    gc: &GcRegistry,
    list_slot: u32,
    value: &Operand,
) -> Result<Value, Error> {
    let value = eval_ref(value, state, gc)?.into_value();
    let list_value = std::mem::replace(&mut state.locals[list_slot as usize], Value::Nil);
    let Value::List(list) = list_value else {
        return Err(Error::internal("List 操作的实参不是 List"));
    };
    Ok(append_list_value(list, value))
}

/// 字典读取; 未命中时取用已求值的缺省值.
pub(super) fn dict_get(
    state: &LinearState,
    gc: &GcRegistry,
    dict: &Operand,
    key: &Operand,
    default: &Operand,
) -> Result<Value, Error> {
    let dict_value = eval_ref(dict, state, gc)?;
    let Value::Dict(map) = dict_value.get() else {
        return Err(Error::internal("Dict 操作的实参不是 Dict"));
    };
    let key_value = eval_ref(key, state, gc)?;
    let key = key_of(key_value.get())?;
    let default_value = eval_ref(default, state, gc)?;
    if let Some(value) = lookup_dict_entry(map, &key) {
        Ok(value)
    } else {
        Ok(default_value.into_value())
    }
}

/// 字典写入; 取走字典槽位后原地修改.
pub(super) fn dict_put(
    state: &mut LinearState,
    gc: &GcRegistry,
    dict_slot: u32,
    key: &Operand,
    value: &Operand,
) -> Result<Value, Error> {
    let key_value = eval_ref(key, state, gc)?;
    let key = key_of(key_value.get())?;
    let value = eval_ref(value, state, gc)?.into_value();
    let dict_value = std::mem::replace(&mut state.locals[dict_slot as usize], Value::Nil);
    let Value::Dict(map) = dict_value else {
        return Err(Error::internal("Dict 操作的实参不是 Dict"));
    };
    Ok(dict_put_value(map, key, value))
}

/// 字典按键查找; 返回 Option.
pub(super) fn dict_lookup(
    state: &LinearState,
    gc: &GcRegistry,
    dict: &Operand,
    key: &Operand,
) -> Result<Value, Error> {
    let dict_value = eval_ref(dict, state, gc)?;
    let Value::Dict(map) = dict_value.get() else {
        return Err(Error::internal("Dict 操作的实参不是 Dict"));
    };
    let key_value = eval_ref(key, state, gc)?;
    let key = key_of(key_value.get())?;
    Ok(lookup_dict_entry(map, &key).map_or_else(option_none, option_some))
}

/// 集合成员判断.
pub(super) fn set_has(
    state: &LinearState,
    gc: &GcRegistry,
    set: &Operand,
    key: &Operand,
) -> Result<Value, Error> {
    let set_value = eval_ref(set, state, gc)?;
    let Value::Set(set) = set_value.get() else {
        return Err(Error::internal("Set 操作的实参不是 Set"));
    };
    let key_value = eval_ref(key, state, gc)?;
    let key = key_of(key_value.get())?;
    Ok(set_contains(set, &key))
}

/// 执行实参内联的专用原语指令; 不是专用指令时返回 false.
pub(super) fn step_specialized(
    instr: &Instr,
    state: &mut LinearState,
    gc: &GcRegistry,
) -> Result<bool, Error> {
    match instr {
        Instr::ListGet {
            slot,
            list,
            index,
            span,
        } => {
            let value = list_get(state, gc, list, index, *span)?;
            set_local(state, *slot, value);
        },
        Instr::ListAppend {
            slot,
            list_slot,
            value,
            ..
        } => {
            let result = list_append(state, gc, *list_slot, value)?;
            set_local(state, *slot, result);
        },
        Instr::DictGet {
            slot,
            dict,
            key,
            default,
            ..
        } => {
            let value = dict_get(state, gc, dict, key, default)?;
            set_local(state, *slot, value);
        },
        Instr::DictPut {
            slot,
            dict_slot,
            key,
            value,
            ..
        } => {
            let result = dict_put(state, gc, *dict_slot, key, value)?;
            set_local(state, *slot, result);
        },
        Instr::DictLookup {
            slot, dict, key, ..
        } => {
            let value = dict_lookup(state, gc, dict, key)?;
            set_local(state, *slot, value);
        },
        Instr::SetHas { slot, set, key, .. } => {
            let value = set_has(state, gc, set, key)?;
            set_local(state, *slot, value);
        },
        _ => return Ok(false),
    }
    Ok(true)
}
