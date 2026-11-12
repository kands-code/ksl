---
updated: 2026-12-12
---

# ksl 数学函数

幂与根, 指数与对数, 三角与双曲函数, 浮点判定与常量.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.

数学函数提供 f32 与 f64 两个版本, 名称以 `F32` 或 `F64` 结尾.
下文中的 `T` 取 `F32` 或 `F64`; 同一函数的两个版本语义相同.
定义域外的结果遵循 IEEE 754, 生成 NaN 或无穷, 不报运行时错误.

## 1. 幂与根

- `Power<T>[base : T, exponent : T] : T`: 幂, 支持小数指数.
- `Sqrt<T>[value : T] : T`: 平方根; 负数得 NaN.

## 2. 指数与对数

- `Exp<T>[value : T] : T`: 自然指数, 即 e 的 value 次幂.
- `Exp2<T>[value : T] : T`: 2 的 value 次幂.
- `Ln<T>[value : T] : T`: 自然对数; 零得负无穷, 负数得 NaN.
- `Log2<T>[value : T] : T`: 以 2 为底的对数.
- `Log10<T>[value : T] : T`: 以 10 为底的对数.
- `LogBase<T>[base : T, value : T] : T`: 以 base 为底 value 的对数; 底为 1 得无穷或 NaN.

## 3. 三角与反三角

- `Sin<T>[value : T] : T`: 正弦.
- `Cos<T>[value : T] : T`: 余弦.
- `Tan<T>[value : T] : T`: 正切.
- `ArcSin<T>[value : T] : T`: 反正弦.
- `ArcCos<T>[value : T] : T`: 反余弦.
- `ArcTan<T>[value : T] : T`: 反正切.
- `ArcTan2<T>[x : T, y : T] : T`: 二参数反正切, 参数顺序为 x, y, 等价于常规 `atan2(y, x)`.

## 4. 双曲与反双曲

- `Sinh<T>[value : T] : T`: 双曲正弦.
- `Cosh<T>[value : T] : T`: 双曲余弦.
- `Tanh<T>[value : T] : T`: 双曲正切.
- `ArcSinh<T>[value : T] : T`: 反双曲正弦.
- `ArcCosh<T>[value : T] : T`: 反双曲余弦.
- `ArcTanh<T>[value : T] : T`: 反双曲正切.

## 5. 浮点判定

- `IsNaN<T>[value : T] : bool`: 是否为 NaN.
- `IsInfinite<T>[value : T] : bool`: 是否为正无穷或负无穷.
- `IsFinite<T>[value : T] : bool`: 是否为有限值, 即既非 NaN 也非无穷.

## 6. 常量

- `Pi<T>[] : T`: 对应精度的圆周率.
