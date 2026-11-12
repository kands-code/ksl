//! 列表原语与共享列表操作.

use std::sync::Arc;

use ksl_base::source::Span;
use ksl_base::types::Type;
use ksl_catalog::ops::{ListOpKind, PairOpKind};
use ksl_diagnostics::error::{ErrorKind, RuntimeError as Error};
use ksl_value::value::{List, Value, list_owned, option_none, option_some};

use super::{Machine, PrimArgs};

mod higher;
mod sort;

/// 列表下标读取; 越界时报错.
#[inline]
pub(super) fn get_list_value(list: &List, index: usize, span: Span) -> Result<Value, Error> {
    list.get_value(index)
        .ok_or_else(|| Error::runtime(ErrorKind::IndexOutOfRange, Some(span)))
}

/// 列表末尾追加, 返回新的列表值.
#[inline]
pub(super) fn append_list_value(mut list: Arc<List>, value: Value) -> Value {
    Arc::make_mut(&mut list).push_back(value);
    Value::List(list)
}

impl Machine {
    /// 配对访问: 取首分量或次分量.
    pub(super) fn pair_prim(
        op: PairOpKind,
        args: &mut Vec<Value>,
        span: Span,
    ) -> Result<Value, Error> {
        let mut args = PrimArgs::new(args, span);
        let Value::Pair(pair) = args.next()? else {
            return Err(Error::internal("配对访问的实参不是配对"));
        };
        Ok(match op {
            PairOpKind::Fst => pair.0.clone(),
            PairOpKind::Snd => pair.1.clone(),
        })
    }

    /// 不回调用户函数的列表原语.
    pub(super) fn list_prim(
        op: ListOpKind,
        args: &mut Vec<Value>,
        ty: &Type,
        span: Span,
    ) -> Result<Value, Error> {
        use ListOpKind as K;
        debug_assert!(!op.is_higher_order(), "高阶操作由循环处理");
        let mut args = PrimArgs::new(args, span);
        match op {
            K::Get | K::Lookup | K::Head | K::IsEmpty => Self::list_access(op, &mut args),
            K::Update
            | K::Insert
            | K::RemoveAt
            | K::Prepend
            | K::Append
            | K::Tail
            | K::Take
            | K::Drop
            | K::Length
            | K::Riffle
            | K::Window
            | K::Zip
            | K::Reverse
            | K::Repeat
            | K::Flatten
            | K::Chunk => Self::list_build(op, &mut args, ty),
            _ => unreachable!("高阶操作由循环处理"),
        }
    }

    /// 不改变列表形态的访问与判定: 索引, 头部与空判定.
    fn list_access(op: ListOpKind, args: &mut PrimArgs) -> Result<Value, Error> {
        use ListOpKind as K;
        let span = args.span;
        Ok(match op {
            K::Get => {
                let list = args.list()?;
                let index = args.count()?;
                get_list_value(&list, index, span)?
            },
            K::Lookup => {
                let list = args.list()?;
                let index = args.count()?;
                match list.get_value(index) {
                    Some(value) => option_some(value),
                    None => option_none(),
                }
            },
            K::Head => args
                .list()?
                .front_value()
                .ok_or_else(|| Error::runtime(ErrorKind::EmptyListHead, Some(span)))?,
            K::IsEmpty => Value::Bool(args.list()?.is_empty()),
            _ => unreachable!("list_access 只接收访问类操作"),
        })
    }

    /// 构造新列表的操作: 索引更新, 截取与窗口.
    fn list_build(op: ListOpKind, args: &mut PrimArgs, ty: &Type) -> Result<Value, Error> {
        use ListOpKind as K;
        match op {
            K::Update
            | K::Insert
            | K::RemoveAt
            | K::Prepend
            | K::Append
            | K::Tail
            | K::Reverse
            | K::Take
            | K::Drop => Self::list_edit(op, args),
            K::Chunk | K::Window | K::Riffle | K::Zip => Self::list_group(op, args),
            K::Repeat | K::Flatten => Self::list_expand(op, args, ty),
            K::Length => Self::list_length(args),
            _ => unreachable!("list_build 只接收构造类操作"),
        }
    }

    /// 修改或截取已有列表.
    fn list_edit(op: ListOpKind, args: &mut PrimArgs) -> Result<Value, Error> {
        use ListOpKind as K;
        let span = args.span;
        let value = match op {
            K::Update => {
                let mut list = args.list()?;
                let index = args.count()?;
                let value = args.next()?;
                if index >= list.len() {
                    return Err(Error::runtime(ErrorKind::IndexOutOfRange, Some(span)));
                }
                Arc::make_mut(&mut list).set(index, value);
                Value::List(list)
            },
            K::Insert => {
                let mut list = args.list()?;
                let index = args.count()?;
                let value = args.next()?;
                if index > list.len() {
                    return Err(Error::runtime(ErrorKind::IndexOutOfRange, Some(span)));
                }
                Arc::make_mut(&mut list).insert(index, value);
                Value::List(list)
            },
            K::RemoveAt => {
                let mut list = args.list()?;
                let index = args.count()?;
                if index >= list.len() {
                    return Err(Error::runtime(ErrorKind::IndexOutOfRange, Some(span)));
                }
                let _ = Arc::make_mut(&mut list).remove_at(index);
                Value::List(list)
            },
            K::Prepend => {
                let mut list = args.list()?;
                let value = args.next()?;
                Arc::make_mut(&mut list).push_front(value);
                Value::List(list)
            },
            K::Append => {
                let list = args.list()?;
                let value = args.next()?;
                append_list_value(list, value)
            },
            K::Tail => Value::List(Arc::new(args.list()?.skip(1))),
            K::Reverse => Value::List(Arc::new(args.list()?.reverse())),
            K::Take | K::Drop => {
                let list = args.list()?;
                let count = args.count()?;
                Value::List(Arc::new(if op == K::Take {
                    list.take(count)
                } else {
                    list.skip(count)
                }))
            },
            _ => unreachable!("list_edit 只接收修改与截取操作"),
        };
        Ok(value)
    }

    /// 分组, 插值, 窗口与配对.
    fn list_group(op: ListOpKind, args: &mut PrimArgs) -> Result<Value, Error> {
        use ListOpKind as K;
        let span = args.span;
        let value = match op {
            K::Chunk => {
                let list = args.list()?;
                let size = args.count()?;
                if size == 0 {
                    return Err(Error::runtime(ErrorKind::InvalidChunkSize, Some(span)));
                }
                let mut chunks: imbl::Vector<Value> = imbl::Vector::new();
                let mut start = 0;
                while start < list.len() {
                    chunks.push_back(Value::List(Arc::new(list.slice(start, size))));
                    start += size;
                }
                Value::List(Arc::new(List::from_values(chunks)))
            },
            K::Window => {
                let list = args.list()?;
                let size = args.count()?;
                if size == 0 {
                    return Err(Error::runtime(ErrorKind::InvalidWindowSize, Some(span)));
                }
                let count = list.len().saturating_add(1).saturating_sub(size);
                let windows: imbl::Vector<Value> = (0..count)
                    .map(|start| Value::List(Arc::new(list.slice(start, size))))
                    .collect();
                Value::List(Arc::new(List::from_values(windows)))
            },
            K::Riffle => {
                let list = list_owned(args.list()?);
                let elem = args.next()?;
                let every = args.count()?;
                if every == 0 {
                    return Err(Error::runtime(ErrorKind::InvalidInterval, Some(span)));
                }
                let mut riffled = list.same_shape();
                for (index, item) in list.to_values().into_iter().enumerate() {
                    if index > 0 && index % every == 0 {
                        riffled.push_back(elem.clone());
                    }
                    riffled.push_back(item);
                }
                Value::List(Arc::new(riffled))
            },
            K::Zip => {
                let first = list_owned(args.list()?).to_values();
                let second = list_owned(args.list()?).to_values();
                let pairs: imbl::Vector<Value> = first
                    .into_iter()
                    .zip(second)
                    .map(|(a, b)| Value::Pair(Arc::new((a, b))))
                    .collect();
                Value::List(Arc::new(List::from_values(pairs)))
            },
            _ => unreachable!("list_group 只接收分组类操作"),
        };
        Ok(value)
    }

    /// 复制, 摊平与长度.
    fn list_expand(op: ListOpKind, args: &mut PrimArgs, ty: &Type) -> Result<Value, Error> {
        use ListOpKind as K;
        let value = match op {
            K::Repeat => {
                let value = args.next()?;
                let count = args.count()?;
                let mut result = List::empty_for(ty);
                for _ in 0..count {
                    result.push_back(value.clone());
                }
                Value::List(Arc::new(result))
            },
            K::Flatten => {
                let list = args.list()?;
                let mut result = List::empty_for(ty);
                for inner in list.to_values() {
                    let Value::List(inner) = inner else {
                        return Err(Error::internal("Flatten 的元素不是 List"));
                    };
                    for item in inner.to_values() {
                        result.push_back(item);
                    }
                }
                Value::List(Arc::new(result))
            },
            _ => unreachable!("list_expand 只接收复制与摊平操作"),
        };
        Ok(value)
    }

    fn list_length(args: &mut PrimArgs) -> Result<Value, Error> {
        let list = args.list()?;
        Ok(Value::U64(
            u64::try_from(list.len()).map_err(|_| Error::internal("List 长度超出 u64 上限"))?,
        ))
    }
}
