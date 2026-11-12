//! 图形能力的内置函数元数据.
//!
//! 纯值与纯数学函数不依赖后端; 窗口, 绘制与资源函数经图形服务调用后端.
//! 图形能力未启用时, 这些名字不进入语言表面.

use ksl_base::name::Name;
use ksl_base::types::Type;

use crate::data::BuiltinVariant;
use crate::macros::capability_builtins;

/// 由零字段 Data 变体生成同名 Rust 枚举与查询函数.
macro_rules! data_enum {
    ($name:ident, $variants:ident, { $($variant:ident),* $(,)? }) => {
        /// 图形输入或窗口选项.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant,)*
        }

        impl $name {
            /// 全部变体, 顺序与 Data 声明一致.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)*];

            /// 变体名.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($variant),)*
                }
            }

            /// 按变体名查找.
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $(stringify!($variant) => Some(Self::$variant),)*
                    _ => None,
                }
            }
        }

        /// Data 表中的零字段变体.
        #[must_use]
        pub fn $variants() -> Vec<BuiltinVariant> {
            vec![
                $(BuiltinVariant {
                    name: stringify!($variant),
                    fields: Vec::new(),
                },)*
            ]
        }
    };
}

data_enum!(Key, key_variants, {
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    Zero, One, Two, Three, Four, Five, Six, Seven, Eight, Nine,
    Apostrophe, Comma, Minus, Period, Slash, Semicolon, Equal,
    LeftBracket, Backslash, RightBracket, Grave,
    Space, Escape, Enter, Tab, Backspace, Insert, Delete,
    Right, Left, Down, Up, PageUp, PageDown, Home, End,
    CapsLock, ScrollLock, NumLock, PrintScreen, Pause,
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    LeftShift, LeftControl, LeftAlt, LeftSuper,
    RightShift, RightControl, RightAlt, RightSuper,
    Kp0, Kp1, Kp2, Kp3, Kp4, Kp5, Kp6, Kp7, Kp8, Kp9,
    KpDecimal, KpDivide, KpMultiply, KpSubtract, KpAdd, KpEnter, KpEqual,
    Back, Menu, VolumeUp, VolumeDown,
});

data_enum!(MouseButton, mouse_button_variants, {
    Left, Right, Middle, Side, Extra, Forward, Back,
});

data_enum!(WindowOption, window_option_variants, {
    Resizable, Fullscreen, Maximized, Topmost, Hidden,
    Undecorated, Transparent, Vsync, HighDpi, AlwaysRun,
});

data_enum!(MouseCursor, mouse_cursor_variants, {
    Default, Arrow, IBeam, Crosshair, PointingHand,
    ResizeEW, ResizeNS, ResizeNWSE, ResizeNESW, ResizeAll, NotAllowed,
});

data_enum!(TextureFilter, texture_filter_variants, {
    Point, Bilinear, Trilinear, Anisotropic4x, Anisotropic8x, Anisotropic16x,
});

data_enum!(TextureWrap, texture_wrap_variants, {
    Repeat, Clamp, MirrorRepeat, MirrorClamp,
});

/// 图形能力的不透明类型名.
pub const OPAQUE_TYPE_NAMES: &[&str] = &["Image", "Texture", "Shader", "RenderTexture"];

/// 图形操作失败.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraphicsError {
    /// 窗口尚未初始化.
    NotInitialized,
    /// 窗口已经初始化.
    AlreadyInitialized,
    /// 图形上下文属于其他任务.
    WrongTask,
    /// 当前没有打开的帧.
    FrameNotOpen,
    /// 当前帧尚未结束.
    FrameAlreadyOpen,
    /// 后端不支持某个窗口选项.
    UnsupportedOption(WindowOption),
    /// 资源句柄无效或已卸载.
    InvalidResource,
    /// 图像像素坐标越界.
    PixelOutOfBounds,
    /// 着色器 uniform 不存在.
    InvalidUniform(String),
    /// 后端失败说明.
    Backend(String),
}

impl GraphicsError {
    /// 变体名.
    #[must_use]
    pub const fn name(&self) -> &'static str {
        match self {
            Self::NotInitialized => "NotInitialized",
            Self::AlreadyInitialized => "AlreadyInitialized",
            Self::WrongTask => "WrongTask",
            Self::FrameNotOpen => "FrameNotOpen",
            Self::FrameAlreadyOpen => "FrameAlreadyOpen",
            Self::UnsupportedOption(_) => "UnsupportedOption",
            Self::InvalidResource => "InvalidResource",
            Self::PixelOutOfBounds => "PixelOutOfBounds",
            Self::InvalidUniform(_) => "InvalidUniform",
            Self::Backend(_) => "Backend",
        }
    }
}

impl std::fmt::Display for GraphicsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotInitialized => f.write_str("窗口尚未初始化"),
            Self::AlreadyInitialized => f.write_str("窗口已经初始化"),
            Self::WrongTask => f.write_str("图形上下文属于其他任务"),
            Self::FrameNotOpen => f.write_str("当前没有打开的帧"),
            Self::FrameAlreadyOpen => f.write_str("当前帧尚未结束"),
            Self::UnsupportedOption(option) => {
                write!(f, "后端不支持窗口选项 {}", option.name())
            },
            Self::InvalidResource => f.write_str("图形资源句柄无效或已卸载"),
            Self::PixelOutOfBounds => f.write_str("图像像素坐标越界"),
            Self::InvalidUniform(name) => {
                write!(f, "着色器 uniform 不存在: {name}")
            },
            Self::Backend(message) => f.write_str(message),
        }
    }
}

/// `GraphicsError` 的 Data 变体.
#[must_use]
pub fn graphics_error_variants() -> Vec<BuiltinVariant> {
    vec![
        BuiltinVariant {
            name: "NotInitialized",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "AlreadyInitialized",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "WrongTask",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "FrameNotOpen",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "FrameAlreadyOpen",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "UnsupportedOption",
            fields: vec![Type::Str],
        },
        BuiltinVariant {
            name: "InvalidResource",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "PixelOutOfBounds",
            fields: Vec::new(),
        },
        BuiltinVariant {
            name: "InvalidUniform",
            fields: vec![Type::Str],
        },
        BuiltinVariant {
            name: "Backend",
            fields: vec![Type::Str],
        },
    ]
}

/// `ShaderValue` 的 Data 变体.
#[must_use]
pub fn shader_value_variants() -> Vec<BuiltinVariant> {
    vec![
        BuiltinVariant {
            name: "Float",
            fields: vec![Type::F32],
        },
        BuiltinVariant {
            name: "Vec2",
            fields: vec![Type::F32, Type::F32],
        },
        BuiltinVariant {
            name: "Vec3",
            fields: vec![Type::F32, Type::F32, Type::F32],
        },
        BuiltinVariant {
            name: "Vec4",
            fields: vec![Type::F32, Type::F32, Type::F32, Type::F32],
        },
        BuiltinVariant {
            name: "Int",
            fields: vec![Type::I32],
        },
        BuiltinVariant {
            name: "Texture",
            fields: vec![texture()],
        },
    ]
}

use Type::{Bool as B, Char as C, F32, I32, Nil as N, Str as S, U8, U32};

capability_builtins! {
    GraphicsBuiltinId,
    "图形内置函数编号",
    pure {
    Vector2X: unary(vector2(), F32),
    Vector2Y: unary(vector2(), F32),
    Vector2Add: binary(vector2()),
    Vector2Sub: binary(vector2()),
    Vector2Scale: fun(vec![vector2(), F32], vector2()),
    Vector2Negate: unary(vector2(), vector2()),
    Vector2Dot: fun(vec![vector2(), vector2()], F32),
    Vector2Length: unary(vector2(), F32),
    Vector2LengthSquared: unary(vector2(), F32),
    Vector2Distance: fun(vec![vector2(), vector2()], F32),
    Vector2DistanceSquared: fun(vec![vector2(), vector2()], F32),
    Vector2Normalize: unary(vector2(), vector2()),
    Vector2Lerp: fun(vec![vector2(), vector2(), F32], vector2()),
    Vector2Rotate: fun(vec![vector2(), F32], vector2()),
    Vector2Min: binary(vector2()),
    Vector2Max: binary(vector2()),
    EqualVector2: fun(vec![vector2(), vector2()], B),
    RectangleX: unary(rectangle(), F32),
    RectangleY: unary(rectangle(), F32),
    RectangleWidth: unary(rectangle(), F32),
    RectangleHeight: unary(rectangle(), F32),
    RectanglePosition: unary(rectangle(), vector2()),
    RectangleSize: unary(rectangle(), vector2()),
    RectangleCenter: unary(rectangle(), vector2()),
    RectangleContainsPoint: fun(vec![rectangle(), vector2()], B),
    RectangleOverlaps: fun(vec![rectangle(), rectangle()], B),
    RectangleIntersection: fun(vec![rectangle(), rectangle()], Type::option(rectangle())),
    CircleContainsPoint: fun(vec![vector2(), F32, vector2()], B),
    CircleOverlapsCircle: fun(vec![vector2(), F32, vector2(), F32], B),
    CircleOverlapsRectangle: fun(vec![vector2(), F32, rectangle()], B),
    TriangleContainsPoint: fun(vec![vector2(), vector2(), vector2(), vector2()], B),
    ColorR: unary(color(), U8),
    ColorG: unary(color(), U8),
    ColorB: unary(color(), U8),
    ColorA: unary(color(), U8),
    ColorFromU32: unary(U32, color()),
    ColorToU32: unary(color(), U32),
    ColorFade: fun(vec![color(), F32], color()),
    ColorLerp: fun(vec![color(), color(), F32], color()),
    EqualColor: fun(vec![color(), color()], B),
}
    effect {
        BeginFrame: fun(vec![], N),
        EndFrame: fun(vec![], N),
        WindowShouldClose: fun(vec![], B),
        SetTargetFPS: fun(vec![I32], N),
        DrawFPS: fun(vec![I32, I32], N),
        GetFrameTime: fun(vec![], F32),
        GetScreenWidth: fun(vec![], I32),
        GetScreenHeight: fun(vec![], I32),
        ClearBackground: fun(vec![color()], N),
        IsKeyPressed: fun(vec![key()], B),
        IsKeyDown: fun(vec![key()], B),
        IsKeyReleased: fun(vec![key()], B),
        IsKeyUp: fun(vec![key()], B),
        IsMouseButtonPressed: fun(vec![mouse_button()], B),
        IsMouseButtonDown: fun(vec![mouse_button()], B),
        IsMouseButtonReleased: fun(vec![mouse_button()], B),
        IsMouseButtonUp: fun(vec![mouse_button()], B),
        GetMousePosition: fun(vec![], vector2()),
        GetMouseDelta: fun(vec![], vector2()),
        GetMouseWheel: fun(vec![], F32),
        GetCharPressed: fun(vec![], Type::option(C)),
        GetKeyPressed: fun(vec![], Type::option(key())),
        SetMouseCursor: fun(vec![mouse_cursor()], N),
        BeginScissor: fun(vec![I32, I32, I32, I32], N),
        EndScissor: fun(vec![], N),
        DrawLine: fun(vec![vector2(), vector2(), F32, color()], N),
        DrawRectangle: fun(vec![rectangle(), color()], N),
        DrawRectangleLines: fun(vec![rectangle(), F32, color()], N),
        DrawRectangleRotated: fun(vec![rectangle(), vector2(), F32, color()], N),
        DrawCircle: fun(vec![vector2(), F32, color()], N),
        DrawCircleLines: fun(vec![vector2(), F32, color()], N),
        DrawTriangle: fun(vec![vector2(), vector2(), vector2(), color()], N),
        DrawTriangleLines: fun(vec![vector2(), vector2(), vector2(), F32, color()], N),
        DrawText: fun(vec![S, I32, I32, I32, color()], N),
        MeasureText: fun(vec![S, I32], I32),
        CaptureScreen: fun(vec![], Type::result(image(), graphics_error())),
        LoadImage: fun(vec![S], Type::result(image(), graphics_error())),
        CreateImage: fun(
        vec![I32, I32, color()],
        Type::result(image(), graphics_error()),
        ),
        ImageWidth: fun(vec![image()], I32),
        ImageHeight: fun(vec![image()], I32),
        GetImageColor: fun(vec![image(), I32, I32], color()),
        SetImageColor: fun(vec![image(), I32, I32, color()], N),
        ExportImage: fun(vec![image(), S], Type::result(N, graphics_error())),
        CreateTexture: fun(vec![image()], Type::result(texture(), graphics_error())),
        UnloadImage: fun(vec![image()], N),
        LoadTexture: fun(vec![S], Type::result(texture(), graphics_error())),
        UnloadTexture: fun(vec![texture()], N),
        TextureWidth: fun(vec![texture()], I32),
        TextureHeight: fun(vec![texture()], I32),
        DrawTexture: fun(vec![texture(), vector2(), color()], N),
        DrawTextureRegion: fun(
        vec![texture(), rectangle(), rectangle(), vector2(), F32, color()],
        N,
        ),
        SetTextureFilter: fun(vec![texture(), texture_filter()], N),
        SetTextureWrap: fun(vec![texture(), texture_wrap()], N),
        GenerateTextureMipmaps: fun(vec![texture()], N),
        LoadShader: fun(
        vec![S, S],
        Type::result(shader(), graphics_error()),
        ),
        LoadShaderFromFragment: fun(vec![S], Type::result(shader(), graphics_error())),
        UnloadShader: fun(vec![shader()], N),
        SetShaderValue: fun(vec![shader(), S, shader_value()], N),
        BeginShaderMode: fun(vec![shader()], N),
        EndShaderMode: fun(vec![], N),
        LoadRenderTexture: fun(
        vec![I32, I32],
        Type::result(render_texture(), graphics_error()),
        ),
        UnloadRenderTexture: fun(vec![render_texture()], N),
        BeginRenderTexture: fun(vec![render_texture()], N),
        EndRenderTexture: fun(vec![], N),
        DrawRenderTexture: fun(vec![render_texture(), vector2(), color()], N),
        SetRenderTextureFilter: fun(vec![render_texture(), texture_filter()], N),
    }
}

/// 二元同类型函数.
fn binary(ty: Type) -> Type {
    fun(vec![ty.clone(), ty.clone()], ty)
}

/// 一元同类型函数.
fn unary(param: Type, ret: Type) -> Type {
    fun(vec![param], ret)
}
/// 函数签名构造.
fn fun(params: Vec<Type>, ret: Type) -> Type {
    Type::function(params, ret)
}

/// 图形 Data 类型.
fn data(name: &str) -> Type {
    Type::data(Name::new(name))
}

fn vector2() -> Type {
    data("Vector2")
}

fn rectangle() -> Type {
    data("Rectangle")
}

fn color() -> Type {
    data("Color")
}

fn key() -> Type {
    data("Key")
}

fn mouse_button() -> Type {
    data("MouseButton")
}

fn mouse_cursor() -> Type {
    data("MouseCursor")
}

fn graphics_error() -> Type {
    data("GraphicsError")
}

fn texture_filter() -> Type {
    data("TextureFilter")
}

fn texture_wrap() -> Type {
    data("TextureWrap")
}

fn image() -> Type {
    Type::opaque(Name::new("Image"))
}

fn texture() -> Type {
    Type::opaque(Name::new("Texture"))
}

fn shader() -> Type {
    Type::opaque(Name::new("Shader"))
}

fn shader_value() -> Type {
    data("ShaderValue")
}

fn render_texture() -> Type {
    Type::opaque(Name::new("RenderTexture"))
}
