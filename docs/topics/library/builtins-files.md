---
updated: 2026-12-09
---

# ksl 文件与目录

ksl 的文件整体读写, 目录, 路径, 文件流与文件错误.
类型记号见 `docs/topics/library/builtins.md` 第 3 节.
标准流与终端见 `docs/topics/library/builtins-stdio.md`.
I/O 的执行模型见 `docs/topics/implementation/scheduler.md`.

## 1. 文件整体读写

UTF-8 无效由 `FileError/InvalidUtf8[path]` 表达; 字节接口不做 UTF-8 校验.

- `ReadFile[path : string] : Result[string, FileError]`
  - 读整个文本文件; 读取规模由文件大小决定, 不设语言级上限.
- `WriteFile[path : string, text : string] : Result[nil, FileError]`
  - 创建或截断后写入文本.
- `AppendFile[path : string, text : string] : Result[nil, FileError]`
  - 创建或追加文本.
- `ReadFileBytes[path : string] : Result[List[u8], FileError]`
  - 读整个文件字节; 读取规模由文件大小决定, 不设语言级上限.
- `WriteFileBytes[path : string, bytes : List[u8]] : Result[nil, FileError]`
  - 创建或截断后写入字节.
- `AppendFileBytes[path : string, bytes : List[u8]] : Result[nil, FileError]`
  - 创建或追加字节.

## 2. 目录与路径

路径谓词只做判断, 路径不存在或查询失败时返回 false.
谓词不保证后续操作成功, 路径可能在此期间变化, 实际操作仍须处理 `FileError`.

- `ListDirectory[path : string] : Result[List[string], FileError]`
  - 返回按名字排序的条目名; 不含 `.` 与 `..`, 不递归.
    任一条目名不是 UTF-8 时报 `FileError/Other[message]`.
- `CreateDirectory[path : string] : Result[nil, FileError]`
  - 创建单层目录.
- `CreateDirectoryAll[path : string] : Result[nil, FileError]`
  - 递归创建目录.
- `RemoveDirectory[path : string] : Result[nil, FileError]`
  - 只删除空目录.
- `RemoveFile[path : string] : Result[nil, FileError]`
  - 删除文件.
- `RenamePath[from : string, to : string] : Result[nil, FileError]`
  - 重命名路径.
- `CopyFile[from : string, to : string] : Result[nil, FileError]`
  - 复制文件.
- `JoinPath[left : string, right : string] : string`
  - 拼接路径; `right` 为绝对路径时结果为 `right`.
- `PathFileName[path : string] : Option[string]`
  - 返回最后一个路径分量; 没有文件名分量时返回 None.
- `PathParent[path : string] : Option[string]`
  - 返回父目录; 根路径没有父目录时返回 None.
- `PathExtension[path : string] : Option[string]`
  - 返回扩展名, 不含点; 没有扩展名时返回 None.
- `PathStem[path : string] : Option[string]`
  - 返回去掉扩展名的文件名; 没有文件名分量时返回 None.
- `IsPathAbsolute[path : string] : bool`
  - 路径为绝对路径时返回 true.
- `FileSize[path : string] : Result[u64, FileError]`
  - 返回路径元数据长度; 目录的长度由宿主定义.
- `IsPathExists[path : string] : bool`
  - 路径存在时返回 true.
- `IsFile[path : string] : bool`
  - 路径是文件时返回 true.
- `IsDirectory[path : string] : bool`
  - 路径是目录时返回 true.
- `GetCurrentDirectory[] : Result[string, FileError]`
  - 返回宿主当前工作目录的绝对路径.
- `GetHomeDirectory[] : Result[string, FileError]`
  - 返回宿主主目录; 无法确定时返回 `FileError/Other[message]`.
- `GetTempDirectory[] : Result[string, FileError]`
  - 返回宿主临时目录.
- `GetModuleDirectory[] : string`
  - 返回当前模块所在目录的绝对路径; 词法确定, 不随调用方变化.
    只能在模块中调用, 交互输入与 `ksl run --code` 报 `ModuleDirectoryOutsideModule`.

`GetCurrentDirectory` 查询失败返回 `FileError/Other[message]`.
文件与目录操作按宿主当前工作目录解释相对路径;
模块 `@Use` 路径仍相对模块文件目录, 二者不混用.

`GetModuleDirectory` 返回代码所在模块的文件目录, 与 `JoinPath` 组合可定位模块内的资源.
路径在加载时已经规范化, 符号链接解析为真实路径.
依赖模块中的调用返回该模块的目录, 函数被其他模块调用时也不变.

## 3. 文件流

文件流以不透明类型 `File` 表示, 句柄方向在打开时确定.
读句柄写入返回 `FileError/NotWritable[]`, 写句柄读取返回 `FileError/NotReadable[]`;
关闭或无效句柄上的操作返回 `FileError/InvalidHandle[]`.
句柄可复制, 关闭影响所有副本; 忘记 `CloseFile` 时由宿主释放资源,
但写缓冲的刷新时机不保证, 长流程应显式 `FlushFile` 或 `CloseFile`.

- `OpenFileRead[path : string] : Result[File, FileError]`
  - 打开读句柄.
- `OpenFileWrite[path : string] : Result[File, FileError]`
  - 截断或创建后打开写句柄.
- `OpenFileAppend[path : string] : Result[File, FileError]`
  - 追加或创建后打开写句柄.
- `CloseFile[file : File] : Result[nil, FileError]`
  - 关闭句柄.
- `FlushFile[file : File] : Result[nil, FileError]`
  - 刷新写缓冲.
- `ReadLineFromFile[file : File] : Result[Option[string], FileError]`
  - 按行读取文本; EOF 为 `Ok[None[]]`.
- `ReadChunkFromFile[file : File, size : u64] : Result[Option[List[u8]], FileError]`
  - 按字节块读取; size 必须为正数.
- `WriteStringToFile[file : File, text : string] : Result[nil, FileError]`
  - 写入文本.
- `WriteBytesToFile[file : File, bytes : List[u8]] : Result[nil, FileError]`
  - 写入字节.
- `ClosedFile[] : File`
  - 返回处于关闭态的句柄; 任何读写都报 `FileError/InvalidHandle[]`.
    没有可用句柄但必须给出 `File` 值时使用, 例如 `@ResultGet` 的默认值.

## 4. 错误

文件, 目录与文件句柄操作使用内置 Data 类型 `FileError`, 变体为:
`NotFound[path]`, `PermissionDenied[path]`, `AlreadyExists[path]`, `InvalidUtf8[path]`,
`NotADirectory[path]`, `IsADirectory[path]`, `DirectoryNotEmpty[path]`,
`InvalidHandle[]`, `NotReadable[]`, `NotWritable[]`, `Other[message]`.
