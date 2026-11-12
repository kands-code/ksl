---
updated: 2026-12-09
---

# ksl 图形纯值

图形能力的类型, 向量, 矩形, 碰撞与颜色.
图形能力是编译期可选能力. 未启用时, 本篇的类型与函数不在语言表面.
CLI 通过 `--features graphics` 启用纯数学, 通过 `--features raylib`
同时启用 raylib 后端.
纯值与纯数学函数不依赖图形后端, 可在无窗口环境运行与测试.
窗口, 输入, 绘制与资源见 `docs/topics/library/builtins-graphics-window.md`.

## 坐标与单位

- 2D 坐标以左上角为原点, x 向右, y 向下; 长度单位为逻辑像素.
- 绘制位置与纹理位置都指左上角.
- 角度使用弧度. 在 y 向下的坐标系中, 正角按屏幕观察为顺时针.
- 旋转原点相对被旋转矩形的左上角; 旋转围绕目标矩形上的该点进行.
- 图像是 CPU 侧 RGBA8 缓冲, 纹理是 GPU 侧采样资源; 两者的宽高都以像素为单位.
- 纹理源矩形以纹理左上角为原点, 可以超出纹理范围; 超出部分按纹理环绕模式采样.
- 纹理默认过滤为 `Point`, 默认环绕为 `Clamp`.
- 渲染纹理与普通纹理使用同一绘制坐标; framebuffer 的上下翻转由后端处理.
- 颜色为 RGBA8, alpha 直通; 整数颜色按 `0xRRGGBBAA` 打包.

## 1. 类型

- `Vector2`: 单变体 `Vec2[x : f32, y : f32]`.
  构造用 `Vector2/Vec2[3.0f32, 4.0f32]`; 模式匹配写作 `Vector2/Vec2[x, y]`.
- `Rectangle`: 单变体 `Rect[x : f32, y : f32, width : f32, height : f32]`.
  构造用 `Rectangle/Rect[10.0f32, 20.0f32, 30.0f32, 40.0f32]`.
- `Color`: 单变体 `Rgba[r : u8, g : u8, b : u8, a : u8]`.
  构造用 `Color/Rgba[255u8, 128u8, 0u8, 255u8]`.
- `Key`: 物理键, 每个常用键一个零字段变体, 例如 `Key/A[]` 与 `Key/F11[]`.
- `MouseButton`: 鼠标按钮, 变体为 `Left`, `Right`, `Middle`, `Side`, `Extra`,
  `Forward` 与 `Back`.
- `MouseCursor`: 鼠标光标, 变体为 `Default`, `Arrow`, `IBeam`, `Crosshair`,
  `PointingHand`, `ResizeEW`, `ResizeNS`, `ResizeNWSE`, `ResizeNESW`,
  `ResizeAll` 与 `NotAllowed`.
- `WindowOption`: 窗口创建选项, 变体为 `Resizable`, `Fullscreen`, `Maximized`,
  `Topmost`, `Hidden`, `Undecorated`, `Transparent`, `Vsync`, `HighDpi`
  与 `AlwaysRun`.
- `TextureFilter`: 纹理过滤, 变体为 `Point`, `Bilinear`, `Trilinear`,
  `Anisotropic4x`, `Anisotropic8x` 与 `Anisotropic16x`.
- `TextureWrap`: 纹理环绕, 变体为 `Repeat`, `Clamp`, `MirrorRepeat` 与 `MirrorClamp`.
- `ShaderValue`: 着色器 uniform 值, 变体为 `Float`, `Vec2`, `Vec3`, `Vec4`, `Int`
  与 `Texture`.
- `Image`: CPU 侧 RGBA8 图像, 不透明资源句柄, 由加载或创建函数返回.
- `Texture`, `Shader` 与 `RenderTexture`: 不透明资源句柄, 由加载或创建函数返回.
- `GraphicsError`: 图形操作失败, 变体如下:
  - `NotInitialized`
  - `AlreadyInitialized`
  - `WrongTask`
  - `FrameNotOpen`
  - `FrameAlreadyOpen`
  - `UnsupportedOption[string]`
  - `InvalidResource`
  - `PixelOutOfBounds`
  - `InvalidUniform[string]`
  - `Backend[string]`

## 2. 向量

- `Vector2X[v : Vector2] : f32`
- `Vector2Y[v : Vector2] : f32`
- `Vector2Add[a : Vector2, b : Vector2] : Vector2`
- `Vector2Sub[a : Vector2, b : Vector2] : Vector2`
- `Vector2Scale[v : Vector2, factor : f32] : Vector2`
- `Vector2Negate[v : Vector2] : Vector2`
- `Vector2Dot[a : Vector2, b : Vector2] : f32`
- `Vector2Length[v : Vector2] : f32`
- `Vector2LengthSquared[v : Vector2] : f32`
- `Vector2Distance[a : Vector2, b : Vector2] : f32`
- `Vector2DistanceSquared[a : Vector2, b : Vector2] : f32`
- `Vector2Normalize[v : Vector2] : Vector2`
  - 零向量返回零向量.
- `Vector2Lerp[a : Vector2, b : Vector2, t : f32] : Vector2`
- `Vector2Rotate[v : Vector2, radians : f32] : Vector2`
  - 按 y 向下坐标系旋转.
- `Vector2Min[a : Vector2, b : Vector2] : Vector2`
- `Vector2Max[a : Vector2, b : Vector2] : Vector2`
- `EqualVector2[a : Vector2, b : Vector2] : bool`
  - 逐分量精确相等. 需要容差时比较距离.

## 3. 矩形与碰撞

- `RectangleX[r : Rectangle] : f32`
- `RectangleY[r : Rectangle] : f32`
- `RectangleWidth[r : Rectangle] : f32`
- `RectangleHeight[r : Rectangle] : f32`
- `RectanglePosition[r : Rectangle] : Vector2`
- `RectangleSize[r : Rectangle] : Vector2`
- `RectangleCenter[r : Rectangle] : Vector2`
- `RectangleContainsPoint[r : Rectangle, point : Vector2] : bool`
  - 左上与右下边界都算包含.
- `RectangleOverlaps[a : Rectangle, b : Rectangle] : bool`
  - 只有正面积交集才算重叠; 边缘接触不算.
- `RectangleIntersection[a : Rectangle, b : Rectangle] : Option[Rectangle]`
  - 无正面积交集时返回 `Option/None[]`.
- `CircleContainsPoint[center : Vector2, radius : f32, point : Vector2] : bool`
- `CircleOverlapsCircle[centerA : Vector2, radiusA : f32, centerB : Vector2,
  radiusB : f32] : bool`
- `CircleOverlapsRectangle[center : Vector2, radius : f32, rect : Rectangle] : bool`
- `TriangleContainsPoint[a : Vector2, b : Vector2, c : Vector2, point : Vector2] : bool`
  - 三角形边界算包含; 退化三角形不包含任何点.

圆的边界算包含; 圆与圆或圆与矩形在距离等于半径和或半径时算相交.
非正尺寸或含非有限坐标的矩形视为空矩形: 包含与重叠返回 false,
交集返回 `Option/None[]`, 圆与矩形碰撞返回 false.

## 4. 颜色

- `ColorR[c : Color] : u8`
- `ColorG[c : Color] : u8`
- `ColorB[c : Color] : u8`
- `ColorA[c : Color] : u8`
- `ColorFromU32[packed : u32] : Color`
- `ColorToU32[c : Color] : u32`
- `ColorFade[c : Color, factor : f32] : Color`
  - 只缩放 alpha, 结果四舍五入并截断到 0 至 255.
- `ColorLerp[a : Color, b : Color, t : f32] : Color`
- `EqualColor[a : Color, b : Color] : bool`
