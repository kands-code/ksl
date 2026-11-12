---
updated: 2026-12-12
---

# ksl 图形窗口与渲染

图形能力的窗口, 帧, 输入, 绘制, 资源与着色器.
类型与纯值函数见 `docs/topics/library/builtins-graphics-values.md`,
窗口特殊形式的完整签名见 `docs/topics/library/special-forms.md` 第 8 节.
图形能力是编译期可选能力; 窗口, 输入, 绘制与资源接口需要图形服务与后端.

## 1. 窗口与帧

窗口由 `@Window` 管理, 不提供手动打开或关闭的内置函数.
`@Window` 创建单个活动窗口并在 `body` 正常返回后关闭, 只能直接出现在 `@Main` 体中,
不能穿过函数或闭包边界.

帧边界由 `BeginFrame[]` 与 `EndFrame[]` 管理. 两者是普通内置函数, 可出现在窗口打开后
的 `@Main` 任务中, 包括由该任务调用的函数内部. 调用方负责配对:
上一帧尚未结束时 `BeginFrame` 报错, 当前没有打开的帧时 `EndFrame` 报错.

窗口上下文绑定到当前 `@Main` 任务.
窗口与帧函数只在 `@Window` 打开的窗口及其 `@Main` 任务中调用; 其他任务调用按运行时错误处理.
`@Window` 的打开失败通过 `Result` 返回; 其他窗口与输入函数调用失败时直接报运行时错误.

- `BeginFrame[] : nil`
  - 开始一帧; 上一帧尚未结束时按运行时错误处理.
- `EndFrame[] : nil`
  - 结束一帧; 当前没有打开的帧时按运行时错误处理.
- `WindowShouldClose[] : bool`
  - 用户请求关闭或窗口未打开时返回 true.
- `SetTargetFPS[fps : i32] : nil`
- `GetFrameTime[] : f32`
  - 上一帧的秒数.
- `GetScreenWidth[] : i32`
- `GetScreenHeight[] : i32`
- `ClearBackground[color : Color] : nil`

## 2. 输入

- `IsKeyPressed[key : Key] : bool`
- `IsKeyDown[key : Key] : bool`
- `IsKeyReleased[key : Key] : bool`
- `IsKeyUp[key : Key] : bool`
- `IsMouseButtonPressed[button : MouseButton] : bool`
- `IsMouseButtonDown[button : MouseButton] : bool`
- `IsMouseButtonReleased[button : MouseButton] : bool`
- `IsMouseButtonUp[button : MouseButton] : bool`
- `GetMousePosition[] : Vector2`
- `GetMouseDelta[] : Vector2`
- `GetMouseWheel[] : f32`
  - 本帧鼠标滚轮位移; 向上为正.
- `GetCharPressed[] : Option[char]`
  - 从字符输入队列取出一个字符; 队列为空返回 `Option/None[]`.
  - 同一帧可多次调用以取完队列.
- `GetKeyPressed[] : Option[Key]`
  - 从按键输入队列取出一个按键; 队列为空返回 `Option/None[]`.
- `SetMouseCursor[cursor : MouseCursor] : nil`
  - 设置鼠标光标外观; 需要窗口已打开.

## 3. 绘制

绘制函数只在已开始的帧内调用.

- `DrawLine[start : Vector2, end : Vector2, thickness : f32, color : Color] : nil`
- `DrawRectangle[rect : Rectangle, color : Color] : nil`
- `DrawRectangleLines[rect : Rectangle, thickness : f32, color : Color] : nil`
- `DrawRectangleRotated[rect : Rectangle, origin : Vector2, rotation : f32,
  color : Color] : nil`
  - `rotation` 使用弧度, 原点相对矩形左上角; 旋转围绕矩形上的该点进行.
- `DrawCircle[center : Vector2, radius : f32, color : Color] : nil`
- `DrawCircleLines[center : Vector2, radius : f32, color : Color] : nil`
- `DrawTriangle[a : Vector2, b : Vector2, c : Vector2, color : Color] : nil`
- `DrawTriangleLines[a : Vector2, b : Vector2, c : Vector2, thickness : f32,
  color : Color] : nil`
- `DrawText[text : string, x : i32, y : i32, size : i32, color : Color] : nil`
  - 使用默认字体, 只支持 ASCII.
- `MeasureText[text : string, size : i32] : i32`
  - 返回默认字体在指定字号下的文本宽度; 只支持 ASCII.
  - 只要求窗口已打开, 不要求帧.
- `DrawFPS[x : i32, y : i32] : nil`
  - 用默认字体绘制当前 FPS.
- `BeginScissor[x : i32, y : i32, width : i32, height : i32] : nil`
  - 设置矩形裁剪; 之后绘制的像素只保留该矩形内的部分.
  - 只在已开始的帧内调用; 与 `EndScissor[]` 配对, 不提供嵌套栈.
- `EndScissor[] : nil`
  - 取消当前矩形裁剪.

## 4. 图像, 纹理与渲染纹理

图像与纹理的资源函数不要求帧, 但要求窗口已打开; 绘制函数与 `CaptureScreen`
只在已开始的帧内调用.

- `CaptureScreen[] : Result[Image, GraphicsError]`
  - 截取当前帧缓冲, 返回新的 `Image`.
  - 先提交待绘制的批次, 再读取帧缓冲.
  - 尺寸取 framebuffer 尺寸; `HighDpi` 下是物理像素.
  - 在渲染纹理内调用时截取该渲染纹理, 不截取窗口.
- `LoadImage[path : string] : Result[Image, GraphicsError]`
  - 相对路径按进程工作目录解析; 模块内可用 `GetModuleDirectory[]` 拼接.
  - 加载后统一转换为 RGBA8.
- `CreateImage[width : i32, height : i32, color : Color]
  : Result[Image, GraphicsError]`
- `ImageWidth[image : Image] : i32`
- `ImageHeight[image : Image] : i32`
- `GetImageColor[image : Image, x : i32, y : i32] : Color`
  - 坐标越界按运行时错误处理.
- `SetImageColor[image : Image, x : i32, y : i32, color : Color] : nil`
  - 坐标越界按运行时错误处理.
- `ExportImage[image : Image, path : string] : Result[nil, GraphicsError]`
  - 按扩展名选择格式, 常见格式为 png, bmp, tga 与 jpg/jpeg; 具体支持范围由 raylib 构建选项决定.
  - 相对路径按进程工作目录解析; 模块内可用 `GetModuleDirectory[]` 拼接.
  - 扩展名不支持或写入失败返回 `GraphicsError/Backend`.
- `CreateTexture[image : Image] : Result[Texture, GraphicsError]`
  - 把图像上传为纹理; 图像仍然有效, 由调用方卸载.
- `UnloadImage[image : Image] : nil`

- `LoadTexture[path : string] : Result[Texture, GraphicsError]`
  - 相对路径按进程工作目录解析; 模块内可用 `GetModuleDirectory[]` 拼接.
- `TextureWidth[texture : Texture] : i32`
- `TextureHeight[texture : Texture] : i32`
- `SetTextureFilter[texture : Texture, filter : TextureFilter] : nil`
  - `Trilinear` 与各向异性过滤需要 mipmap; 未生成时后端按可用级别近似.
- `SetTextureWrap[texture : Texture, wrap : TextureWrap] : nil`
  - `Repeat` 在源矩形超出纹理时平铺; `Clamp` 拉伸边缘像素;
    `MirrorRepeat` 镜像平铺; `MirrorClamp` 镜像后拉伸边缘.
- `GenerateTextureMipmaps[texture : Texture] : nil`
  - 为纹理生成 mipmap 链.
- `DrawTexture[texture : Texture, position : Vector2, color : Color] : nil`
  - 按纹理自然尺寸绘制.
- `DrawTextureRegion[texture : Texture, source : Rectangle, dest : Rectangle,
  origin : Vector2, rotation : f32, color : Color] : nil`
  - `source` 以纹理像素为单位, `dest` 以屏幕像素为单位.
  - `origin` 相对 `dest` 左上角, 旋转围绕目标矩形上的该点进行.
- `UnloadTexture[texture : Texture] : nil`

- `LoadRenderTexture[width : i32, height : i32] : Result[RenderTexture, GraphicsError]`
- `UnloadRenderTexture[target : RenderTexture] : nil`
- `BeginRenderTexture[target : RenderTexture] : nil`
- `EndRenderTexture[] : nil`
- `DrawRenderTexture[target : RenderTexture, position : Vector2, color : Color] : nil`
  - 按屏幕坐标方向绘制; 渲染纹理的上下翻转由后端处理.
- `SetRenderTextureFilter[target : RenderTexture, filter : TextureFilter] : nil`

资源句柄只保存后端编号; 卸载由显式函数或 `@Window` 结束时的窗口关闭完成.
窗口关闭后, 未显式卸载的图像, 纹理, 着色器与渲染纹理随图形上下文一起释放.

## 5. 着色器

- `LoadShader[vertex_path : string, fragment_path : string]
  : Result[Shader, GraphicsError]`
- `LoadShaderFromFragment[fragment_path : string] : Result[Shader, GraphicsError]`
  - 使用后端默认顶点着色器.
  - 相对路径按进程工作目录解析; 模块内可用 `GetModuleDirectory[]` 拼接.
- `UnloadShader[shader : Shader] : nil`
- `SetShaderValue[shader : Shader, name : string, value : ShaderValue] : nil`
  - uniform 不存在按运行时错误处理.
  - `ShaderValue` 的 `Texture` 变体把纹理绑定到 sampler uniform; 纹理必须保持有效.
- `BeginShaderMode[shader : Shader] : nil`
- `EndShaderMode[] : nil`

着色器源格式由后端决定; raylib 后端使用 GLSL, 并遵循 raylib 的默认顶点着色器与内置 uniform 约定.
着色器编译细节由后端日志给出; 加载失败返回通用错误.
`BeginShaderMode` 与 `EndShaderMode` 只在已开始的帧内调用.
