---
updated: 2026-12-12
---

# ksl 数值转换

整数与浮点之间的显式转换.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.
字符与标量值的转换见 `docs/topics/library/builtins-string.md` 第 2 节.

整数与浮点之间的转换不做静默截断, 超出目标范围时报运行时错误.
转到 f32, 以及 i64 或 u64 转到 f64 时允许精度损失; 其余拓宽转换精确.
f64 转 f32 按 IEEE 754 舍入, 溢出得无穷.
检查版本在结果不可表示时返回 `Option/None[]`, 见第 4 节.

## 1. 整数到浮点

- i64: `I64ToF64` 与 `I64ToF32`; 允许精度损失.
- i32: `I32ToF64` 与 `I32ToF32`; f64 精确, f32 可损失.
- u32: `U32ToF64` 与 `U32ToF32`; f64 精确, f32 可损失.
- u64: `U64ToF64` 与 `U64ToF32`; 允许精度损失.

函数签名均为 `[value : 源类型] : 目标类型`.

## 2. 浮点之间

- `F32ToF64[value : f32] : f64`
  - f32 转 f64, 精确.
- `F64ToF32[value : f64] : f32`
  - f64 转 f32, 按 IEEE 754 舍入, 溢出得无穷.

## 3. 整数之间

- `U8ToI64`: u8 到 i64, 精确.
- `U8ToI32`: u8 到 i32, 精确.
- `U8ToU32`: u8 到 u32, 精确.
- `U8ToU64`: u8 到 u64, 精确.
- `I32ToI64`: i32 到 i64, 精确.
- `I32ToU64`: i32 到 u64, 负数报错.
- `U32ToI64`: u32 到 i64, 精确.
- `U32ToU64`: u32 到 u64, 精确.
- `I64ToI32`: i64 到 i32, 超出 i32 范围报错.
- `I64ToU32`: i64 到 u32, 负数或超出 u32 范围报错.
- `I64ToU64`: i64 到 u64, 负数报错.
- `I64ToU8`: i64 到 u8, 超出 u8 范围报错.
- `U64ToI64`: u64 到 i64, 超出 i64 范围报错.
- `U64ToI32`: u64 到 i32, 超出 i32 范围报错.
- `U64ToU32`: u64 到 u32, 超出 u32 范围报错.
- `U64ToU8`: u64 到 u8, 超出 u8 范围报错.
- `I32ToU8`: i32 到 u8, 超出 u8 范围报错.
- `I32ToU32`: i32 到 u32, 负数报错.
- `U32ToI32`: u32 到 i32, 超出 i32 范围报错.
- `U32ToU8`: u32 到 u8, 超出 u8 范围报错.

函数签名均为 `[value : 源类型] : 目标类型`.

## 4. 检查转换

检查转换在结果可表示时返回 `Option/Some[值]`, 否则返回 `Option/None[]`.

- i64: `CheckedI64ToI32`, `CheckedI64ToU8`, `CheckedI64ToU32`, `CheckedI64ToU64`.
- i32: `CheckedI32ToU8`, `CheckedI32ToU32`, `CheckedI32ToU64`.
- u64: `CheckedU64ToI64`, `CheckedU64ToI32`, `CheckedU64ToU32`, `CheckedU64ToU8`.
- u32: `CheckedU32ToI32`, `CheckedU32ToU8`.

拓宽转换不会失败, 不提供检查版本.
浮点转整数的检查版本见 `docs/topics/library/builtins-arithmetic.md` 第 3 节.
