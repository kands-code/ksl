---
updated: 2026-12-12
---

# ksl 位运算与移位

整数的按位运算与移位.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.

函数名由操作名加类型后缀组成. 整数后缀为 `I64`, `I32`, `U8`, `U32` 与 `U64`.
例如 `BitAnd<T>` 对应 `BitAndI64`, `BitAndI32`, `BitAndU8`, `BitAndU32` 与 `BitAndU64`.

- 移位为全函数且满足结合律: 位数达到或超过字宽时结果为 0.
  移出的位直接丢弃, 不报运行时错误.
- `ShiftRight` 一律按逻辑右移, 高位补 0; 有符号类型不会做算术右移.
- `BitNot` 按位取反, `BitReverse` 反转位序, `BitCount` 返回置位个数.

- `ShiftLeft<T>[value : T, bits : u8] : T`: 逻辑左移, 低位补 0.
- `ShiftRight<T>[value : T, bits : u8] : T`: 逻辑右移, 高位补 0.
- `BitOr<T>[left : T, right : T] : T`: 按位或.
- `BitAnd<T>[left : T, right : T] : T`: 按位与.
- `BitXor<T>[left : T, right : T] : T`: 按位异或.
- `BitNot<T>[value : T] : T`: 按位取反.
- `BitReverse<T>[value : T] : T`: 反转位序.
- `BitCount<T>[value : T] : u64`: 返回置位个数.
