---
updated: 2026-12-12
---

# ksl 数值比较与布尔

标量相等性与大小比较, 以及布尔运算.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.
字符串与字符的相等性见 `docs/topics/library/builtins-string.md` 第 1 节与第 2 节.

## 1. 数值比较

全部数值类型提供相等与四种大小比较. 函数名由比较名加类型后缀组成,
后缀为 `I64`, `I32`, `U8`, `U32`, `U64`, `F64` 与 `F32`.
例如 `Less<T>` 对应 `LessI64`, `LessU8`, `LessF64` 等具体函数.

- `Equal<T>[left : T, right : T] : bool`: 相等.
- `Less<T>[left : T, right : T] : bool`: 小于.
- `LessOrEqual<T>[left : T, right : T] : bool`: 小于等于.
- `Greater<T>[left : T, right : T] : bool`: 大于.
- `GreaterOrEqual<T>[left : T, right : T] : bool`: 大于等于.

相等性按类型提供. 列表与 Data 不提供内置相等性, 由用户自行定义.
f32 与 f64 的 NaN 相等比较为假; NaN 与其他值的四种大小比较都为假.

## 2. 布尔

布尔函数的参数先求值, 无短路语义.

- `Not[value : bool] : bool`: 逻辑非.
- `And[left : bool, right : bool] : bool`: 逻辑与.
- `Or[left : bool, right : bool] : bool`: 逻辑或.
- `EqualBool[left : bool, right : bool] : bool`: 相等.
