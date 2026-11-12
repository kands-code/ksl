---
updated: 2026-12-12
---

# ksl 字符串与字符

ksl 的字符串操作, 字符谓词, 编解码与解析函数.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.
字面值形态见 `docs/topics/language/syntax.md` 第 4.2 节.

## 1. 字符串操作

字符串操作以 `String` 前缀命名.
需要分隔符的拼接先用 `@ListRiffle[list, separator, 1u64]` 交替插入.
字符列表往返适合字符级处理; 普通文本处理优先使用 `StringSplit`, `StringLines` 与 `StringWords`.

- `StringLength[text : string] : u64`
  - 返回 Unicode 标量数量.
- `StringSplit[text : string, separator : string] : List[string]`
  - 按非空分隔符拆分, 保留空片段; 分隔符为空时返回只含原串的单元素列表.
- `StringSplitOnce[text : string, separator : string] : Option[Pair[string, string]]`
  - 在首个非空分隔符处拆成前后两段; 未命中或分隔符为空时返回 None.
- `StringRepeat[text : string, count : u64] : string`
  - 返回重复 count 次的文本; count 为 0 时为空串.
- `StringPadStart[text : string, width : u64, fill : char] : string`
  - 在左侧用 fill 补齐到 width 个字符; 已达宽度时原样返回.
- `StringPadEnd[text : string, width : u64, fill : char] : string`
  - 在右侧用 fill 补齐到 width 个字符; 已达宽度时原样返回.
- `StringCharAt[text : string, index : u64] : Option[char]`
  - 按 Unicode 标量下标取字符; 越界返回 None.
- `StringLines[text : string] : List[string]`
  - 按 `\n` 与 `\r\n` 分行, 不产生末尾空行; 空串返回空列表.
- `StringWords[text : string] : List[string]`
  - 按 Unicode 空白拆词, 丢弃空片段.
- `StringTrim[text : string] : string`
  - 去除两端 Unicode 空白.
- `StringTrimStart[text : string] : string`
  - 去除开头 Unicode 空白.
- `StringTrimEnd[text : string] : string`
  - 去除结尾 Unicode 空白.
- `StringStartsWith[text : string, prefix : string] : bool`
  - 是否以指定前缀开头.
- `StringEndsWith[text : string, suffix : string] : bool`
  - 是否以指定后缀结尾.
- `StringContains[text : string, needle : string] : bool`
  - 是否含指定子串.
- `StringIndexOf[text : string, needle : string] : Option[u64]`
  - 返回首个匹配的 Unicode 标量下标; 未命中返回 None.
    空子串按空匹配处理, 返回 Some[0].
- `StringUppercase[text : string] : string`
  - 返回 Unicode 大写转换结果.
- `StringLowercase[text : string] : string`
  - 返回 Unicode 小写转换结果.
- `StringJoin[parts : List[string]] : string`
  - 连接字符串列表.
- `StringReplace[text : string, from : string, replacement : string] : string`
  - 将第一处字面量 from 替换为 replacement; 替换串按字面处理, 不解析捕获组.
    空 from 按空匹配处理, 在开头插入 replacement.
- `StringReplaceAll[text : string, from : string, replacement : string] : string`
  - 替换全部非重叠的字面量匹配; 替换串按字面处理.
    空 from 按空匹配处理, 在每个字符边界插入 replacement.
- `StringSlice[text : string, start : u64, end : u64] : string`
  - 按字符取子串; 区间左闭右开, 越界处截到串长.
    起点不小于终点时返回空串.
- `StringToChars[text : string] : List[char]`
  - 拆分为字符列表.
- `CharsToString[chars : List[char]] : string`
  - 合并为字符串.

字符串比较函数签名均为 `[left : string, right : string] : bool`:

- `EqualString`: 相等.
- `LessString`: 按 Unicode 标量序小于.
- `LessOrEqualString`: 按 Unicode 标量序小于等于.
- `GreaterString`: 按 Unicode 标量序大于.
- `GreaterOrEqualString`: 按 Unicode 标量序大于等于.

字符串比较按 Unicode 标量序, 与 Dict 和 Set 的字符串排序一致.

## 2. 字符

- `EqualChar[left : char, right : char] : bool`
  - 判断两个字符是否相等.
- `CharToU32[value : char] : u32`
  - 返回 Unicode 标量值.
- `U32ToChar[value : u32] : char`
  - 由标量值构造字符; 非法标量值报错.
- `CheckedU32ToChar[value : u32] : Option[char]`
  - 由标量值构造字符; 非法标量值返回 None.

需要比较字符大小时, 用 `LessU32` 等比较转换后的标量值; 不单设 char 排序函数.

## 3. 字符谓词

- `IsWhitespace[value : char] : bool`
  - 按 Unicode White_Space 判定.
- `IsAsciiDigit[value : char] : bool`
  - 判定 ASCII 的 0 到 9.
- `IsLetter[value : char] : bool`
  - 按 Unicode Alphabetic 属性判定.
- `IsUppercase[value : char] : bool`
  - 按 Unicode Uppercase 属性判定.
- `IsLowercase[value : char] : bool`
  - 按 Unicode Lowercase 属性判定.
- `IsAlphanumeric[value : char] : bool`
  - 按 Alphabetic 或 Numeric 属性判定.

`IsAsciiDigit` 只认 ASCII 数字, 与整数解析函数一致.
Unicode 数字对 `IsAlphanumeric` 为真.

## 4. 编解码

编解码函数只处理 UTF-8, 不做其他编码的隐式转换.

- `EncodeUtf8[text : string] : List[u8]`
  - 编码为 UTF-8 字节; 不会失败.
- `DecodeUtf8[bytes : List[u8]] : Result[string, Utf8Error]`
  - 解码 UTF-8; 非法序列返回 `Utf8Error/Invalid[offset]`,
    结尾不完整返回 `Utf8Error/Incomplete[offset]`, 偏移按字节计.

## 5. 解析

解析错误是内置 Data 类型 `NumberParseError`, 变体为:
`Empty[]`, `Invalid[]`, `OutOfRange[]`.

整数解析的失败为: 空串 `Empty`, 非法字符 `Invalid`, 范围溢出 `OutOfRange`.
浮点解析的失败为: 空串 `Empty`, 非法格式 `Invalid`.
浮点解析接受 `inf`, `infinity` 与 `NaN`, 溢出按浮点规则得到无穷, 不算错误.

- `ParseI64`: `Result[i64, NumberParseError]`.
- `ParseI32`: `Result[i32, NumberParseError]`.
- `ParseU8`: `Result[u8, NumberParseError]`.
- `ParseU32`: `Result[u32, NumberParseError]`.
- `ParseU64`: `Result[u64, NumberParseError]`.
- `ParseF32`: `Result[f32, NumberParseError]`.
- `ParseF64`: `Result[f64, NumberParseError]`.
