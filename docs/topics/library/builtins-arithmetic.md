---
updated: 2026-12-12
---

# ksl 算术与取整

整数与浮点算术, 绝对值, 取整, 最值, 符号, 夹取与溢出策略.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.
数值类型见 `docs/topics/language/types.md` 第 2.1 节.

函数名由操作名加类型后缀组成. 整数后缀为 `I64`, `I32`, `U8`, `U32` 与 `U64`;
浮点后缀为 `F64` 与 `F32`. 例如 `Add<T>` 对应 `AddI64` 与 `AddF64` 等具体函数.
运算全部单态化, 不做隐式类型转换.

## 1. 整数算术

默认整数运算在溢出或下溢时报运行时错误, 无符号类型同样.
除数为零报运行时错误. 被除数为类型最小值且除数为 -1 时,
`Remainder` 与 `Modulo` 返回 0, 其他除法运算报溢出.

- `Add<T>`: 全部整数; 两数之和, 溢出报错.
- `Sub<T>`: 全部整数; 两数之差, 下溢报错.
- `Neg<T>`: i64 与 i32; 最小值取负报错.
- `Mul<T>`: 全部整数; 两数之积, 溢出报错.
- `Divide<T>`: 全部整数; 向下取整, 商向负无穷取整.
- `Quotient<T>`: i64 与 i32; 向零截断.
- `Remainder<T>`: i64 与 i32; 符号随被除数.
- `Modulo<T>`: 全部整数; 符号随除数.

## 2. 浮点算术

f32 与 f64 遵循 IEEE 754: 溢出得无穷, 除零得无穷或 NaN, 不报运行时错误.
NaN 相等比较为假, 相关判定见 `docs/topics/library/builtins-math.md` 第 5 节.

- `Add<T>`: 两数之和.
- `Sub<T>`: 两数之差.
- `Neg<T>`: 相反数.
- `Mul<T>`: 两数之积.
- `Divide<T>`: 两数之商.
- `Remainder<T>`: 符号随被除数, 除零为 NaN.
- `Modulo<T>`: 符号随除数, 除零为 NaN.

## 3. 绝对值与取整

- `AbsI64`: i64; 绝对值, 最小值取绝对值报错.
- `AbsI32`: i32; 绝对值, 最小值取绝对值报错.
- `AbsF64`: f64; 绝对值.
- `AbsF32`: f32; 绝对值.

取整函数返回 i64, 结果不是有限值或超出 i64 范围时报运行时错误, 不做截断.

- `Truncate<T>`: 向零截断, 丢弃小数部分.
- `Round<T>`: 银行家舍入, 平局取偶.
- `Ceiling<T>`: 向正无穷取整.
- `Floor<T>`: 向负无穷取整.

`T` 取 `F64` 或 `F32`. 对应的检查版本在 NaN, 无穷或结果超出 i64 范围时返回
`Option/None[]`: `CheckedTruncate<T>`, `CheckedRound<T>`, `CheckedCeiling<T>`
与 `CheckedFloor<T>`.

## 4. 最值, 符号与夹取

最值函数接受两个同类型参数, 返回较小或较大者.

- `MinI64` 与 `MaxI64`: i64.
- `MinI32` 与 `MaxI32`: i32.
- `MinU8` 与 `MaxU8`: u8.
- `MinU32` 与 `MaxU32`: u32.
- `MinU64` 与 `MaxU64`: u64.
- `MinF64` 与 `MaxF64`: f64.
- `MinF32` 与 `MaxF32`: f32.

f32 与 f64 的最值在任一参数为 NaN 时返回另一个参数; 两个参数都是 NaN 时返回 NaN.

- `SignI64`: i64; 返回 -1, 0 或 1.
- `SignI32`: i32; 返回 -1, 0 或 1.
- `SignF64`: f64; 负零返回 -1.0, 正零返回 1.0, NaN 返回 NaN.
- `SignF32`: f32; 负零返回 -1.0, 正零返回 1.0, NaN 返回 NaN.

夹取函数签名均为 `[value : T, low : T, high : T] : T`, 把 value 限制在 low 与 high 之间.
下界大于上界, 或浮点边界为 NaN 时报错; value 为 NaN 时保留 NaN.

- `ClampI64`: i64.
- `ClampI32`: i32.
- `ClampU8`: u8.
- `ClampU32`: u32.
- `ClampU64`: u64.
- `ClampF64`: f64.
- `ClampF32`: f32.

## 5. 整数幂

- `PowerI64[base : i64, exponent : u32] : i64`
  - 返回整数幂; 溢出报运行时错误. 0 的 0 次幂为 1.

## 6. 溢出策略

默认整数运算在溢出时报运行时错误.
以下函数提供显式策略, 语义与 Rust 的同名整数方法一致.
三种策略都不报溢出错误.

- 回绕 `Wrapping`: 结果按二进制补码回绕, 等价于对 2^N 取模.
- 饱和 `Saturating`: 结果限制在类型取值范围内.
- 检查 `Checked`: 可表示时返回 `Option/Some[值]`, 否则返回 `Option/None[]`.

例如 `WrappingAddI64` 与 `CheckedMulU8`; 操作部分与类型后缀的规则同默认运算.
`Wrapping`, `Saturating` 与 `Checked` 的 Add/Sub/Mul 覆盖 i64, i32, u8, u32 与 u64;
整数幂只有 i64 版本, 即 `WrappingPowerI64`, `SaturatingPowerI64` 与 `CheckedPowerI64`.
`SaturatingPowerI64` 在负底数与奇次幂溢出时取 i64 最小值, 其余溢出取 i64 最大值.

Checked 只判断结果是否存在, 不区分上溢与下溢.
除法, 余数, 取模与移位不提供回绕或饱和版本; 除零仍按默认规则报运行时错误.
浮点算术遵循 IEEE 754, 不使用回绕或饱和策略.
