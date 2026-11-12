//! 抽象语法树.
//!
//! 节点按语言结构分家族定义, 特殊形式各有专属变体.
//! 每种节点携带源码区间, 供诊断渲染与 LSP 使用.

use ksl_base::name::Name;
use ksl_base::source::Span;
pub use ksl_catalog::forms::{FormKind, special_form_names};
pub use ksl_catalog::names::{HighlightGroup, highlight_group};
pub use ksl_catalog::ops::{
    DictOpKind, ListOpKind, OptionOpKind, PairOpKind, SetOpKind, dict_op_kind, list_op_kind,
    operation_names, option_op_kind, pair_op_kind, set_op_kind,
};

/// 带源码区间的语法节点包装.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spanned<T> {
    pub node: T,
    pub span: Span,
}

impl<T> Spanned<T> {
    /// 组合节点与源码区间.
    pub fn new(node: T, span: Span) -> Self {
        Self { node, span }
    }
}

/// 类型表达式; 出现在绑定标注, `@Fn`/`@Def` 签名与 `@Data` 字段等处.
#[derive(Debug, Clone, PartialEq)]
pub enum TypeExpr {
    /// 具名类型: 内置类型或 Data 类型名, 如 `i64`, `Shape`.
    Named(Spanned<Name>),
    /// 内置参数化容器: `List[T]`, `Dict[K, V]`, `Set[T]`, `Option[T]`,
    /// `Result[T, E]`, `Pair[A, B]`, `Task[R]`, `Sender[T]` 与 `Receiver[T]`.
    Generic {
        name: Spanned<Name>,
        args: Vec<TypeExpr>,
    },
    /// 函数类型: `Fn[[参数, ...] : 返回]`, 与 `@Fn` 形态同构.
    Fn {
        span: ksl_base::source::Span,
        params: Vec<TypeExpr>,
        ret: Box<TypeExpr>,
    },
}

/// 调用头部: 普通名字或类型限定名 `Type/Constructor`.
#[derive(Debug, Clone, PartialEq)]
pub struct Head {
    pub qualifier: Option<Spanned<Name>>,
    pub name: Spanned<Name>,
}

/// 格式化字符串的插值片段; 表达式在语法阶段完成变量与字面量校验.
#[derive(Debug, Clone, PartialEq)]
pub enum FStrAstPart {
    Text(String),
    Interp {
        expr: Box<Expr>,
        spec: Option<String>,
    },
}

/// 表达式节点.
#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    I64(i64),
    I32(i32),
    U8(u8),
    U32(u32),
    U64(u64),
    F32(f32),
    F64(f64),
    Char(char),
    Str(String),
    FStr(Vec<FStrAstPart>),
    Bool(bool),
    /// nil 字面值.
    Nil,
    Ident(Name),
    /// 列表字面量 `{a, b, c}`.
    List(Vec<Expr>),
    /// 配对记号 `(a, b)`.
    Pair(Box<Expr>, Box<Expr>),
    /// 普通调用 `f[x, y]`.
    Call {
        head: Head,
        args: Vec<Expr>,
    },
    /// 后缀调用: 对任意表达式结果的应用 `expr[x, y]`, 可链式.
    ///
    /// 每对方括号是一次完整调用, 不做柯里化; 调用目标须为函数类型.
    Apply {
        callee: Box<Expr>,
        args: Vec<Expr>,
    },
    Special(Special),
}

/// 带区间的表达式, 供检查错误定位.
pub type Expr = Spanned<ExprKind>;

/// 特殊形式节点家族.
#[derive(Debug, Clone, PartialEq)]
pub enum Special {
    /// `@Let[绑定目标, 值]`.
    Let {
        target: LetTarget,
        value: Box<Expr>,
    },
    /// `@Block[语句, ...]`, 值为最后一条语句.
    Block(Vec<Expr>),
    /// `@If[cond, then, else]`.
    If {
        cond: Box<Expr>,
        then: Box<Expr>,
        els: Box<Expr>,
    },
    /// `@Which[{(cond, value), ...}, fallback]`.
    Which {
        branches: Vec<(Expr, Expr)>,
        fallback: Box<Expr>,
    },
    /// 匿名函数 `@Fn[[x : i64] : i64, 体]`; 值即函数.
    Fn {
        params: Vec<Param>,
        ret: TypeExpr,
        body: Box<Expr>,
    },
    /// 具名函数定义 `@Def[名字, [x : i64] : i64, 体]`; 语句, 值 nil.
    Def(Def),
    /// 退出 `@Exit[code]`; 类型 Never, 只能出现在执行上下文的顶层控制流中.
    Exit {
        code: Box<Expr>,
    },
    /// 模块入口 `@Main[语句, ...]`.
    MainBlock(Vec<Expr>),
    /// 启动任务: `@Spawn[函数, 实参...]`.
    Spawn {
        func: Box<Expr>,
        args: Vec<Expr>,
    },
    /// 让任务独立于父任务: `@Detach[task]`.
    Detach {
        task: Box<Expr>,
    },
    /// 取消任务: `@Cancel[task]`.
    Cancel {
        task: Box<Expr>,
    },
    /// 构造 Channel: `@Channel[]`, 返回 `Pair[Sender[T], Receiver[T]]`.
    Channel,
    /// 关闭 Channel 端点: `@Close[sender]` 或 `@Close[receiver]`.
    Close {
        target: Box<Expr>,
    },
    /// 在原始模式下执行 body: `@WithRawMode[stdio, body]`.
    WithRawMode {
        stdio: Box<Expr>,
        body: Box<Expr>,
    },
    /// 在窗口中执行 body: `@Window[width, height, title, options, body]`.
    Window {
        width: Box<Expr>,
        height: Box<Expr>,
        title: Box<Expr>,
        options: Box<Expr>,
        body: Box<Expr>,
    },
    /// `@Send[sender, 消息]`.
    SendMessage {
        sender: Box<Expr>,
        message: Box<Expr>,
    },
    /// `@DataGet[值, 下标]`, 读取单变体 Data 的字段.
    DataGet {
        value: Box<Expr>,
        index: Box<Expr>,
    },
    /// `@Receive[receiver, 超时]`.
    ReceiveMessage {
        receiver: Box<Expr>,
        timeout: Box<Expr>,
    },
    /// `@Join[task]`.
    Join {
        task: Box<Expr>,
    },
    /// `@SetTimer[sender, 消息, 毫秒]`.
    SetTimerMessage {
        sender: Box<Expr>,
        message: Box<Expr>,
        millis: Box<Expr>,
    },
    /// `@CancelTimer[定时编号]`.
    CancelTimer {
        id: Box<Expr>,
    },
    /// `@Sleep[毫秒]`.
    Sleep {
        millis: Box<Expr>,
    },
    /// `@Fix[定义, ...]`, 仅接受 `@Def`.
    Fix(Vec<Def>),
    /// `@Data[Name, {Variant[字段, ...], ...}]`, 仅允许出现在顶层.
    Data {
        name: Spanned<Name>,
        variants: Vec<DataVariant>,
    },
    /// `@Export[名字, ..., ^类型, ...]`, 仅允许出现在顶层.
    Export {
        items: Vec<ExportItem>,
    },
    /// `@Use[{名字, (旧名, 新名), ^类型, ^(旧名, 新名)}, "路径"]`.
    Use {
        items: Vec<UseItem>,
        path: String,
    },
    /// `@Match[值, {(模式, 结果), ...}]`.
    Match {
        value: Box<Expr>,
        arms: Vec<MatchArm>,
    },
    /// 列表操作族, 形态与类型规则各异, 由类型检查阶段逐项校验.
    ListOp {
        op: ListOpKind,
        args: Vec<Expr>,
    },
    Dict {
        entries: Vec<Expr>,
    },
    Set {
        items: Vec<Expr>,
    },
    PairOp {
        op: PairOpKind,
        args: Vec<Expr>,
    },
    DictOp {
        op: DictOpKind,
        args: Vec<Expr>,
    },
    SetOp {
        op: SetOpKind,
        args: Vec<Expr>,
    },
    /// `@IsSome[opt]` 等 Option 与 Result 的便捷操作.
    OptionOp {
        op: OptionOpKind,
        args: Vec<Expr>,
    },
    /// `@Assert[条件, 信息]`: 条件为假则断言失败, 为真则继续.
    Assert {
        cond: Box<Expr>,
        message: Box<Expr>,
    },
    /// `@Panic[信息]`: 主动中止.
    Panic {
        message: Box<Expr>,
    },
    /// `@Todo[信息]`: 尚未实现.
    Todo {
        message: Box<Expr>,
    },
    /// `@Unreachable[信息]`: 不该到达的分支.
    Unreachable {
        message: Box<Expr>,
    },
}

/// 绑定目标: `名字` 或 `名字 : 类型`.
#[derive(Debug, Clone, PartialEq)]
pub struct BindingTarget {
    /// `_` 表示显式丢弃.
    pub name: Option<Spanned<Name>>,
    pub ty: Option<TypeExpr>,
}

/// `@Let` 的目标.
///
/// Pair 与 Data 的叶子都是 [`BindingTarget`].
#[derive(Debug, Clone, PartialEq)]
pub enum LetTarget {
    Binding(BindingTarget),
    Pair {
        left: BindingTarget,
        right: BindingTarget,
    },
    Data {
        head: Head,
        fields: Vec<BindingTarget>,
    },
}

/// 具名函数定义: `@Def[名字, [参数...] : 返回类型, 体]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Def {
    pub name: Spanned<Name>,
    pub params: Vec<Param>,
    pub ret: TypeExpr,
    pub body: Box<Expr>,
}

/// 函数形参: `x : i64`.
#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: Spanned<Name>,
    pub ty: TypeExpr,
}

/// `@Data` 变体: `Circle[f64, f64]`.
#[derive(Debug, Clone, PartialEq)]
pub struct DataVariant {
    pub name: Spanned<Name>,
    pub fields: Vec<TypeExpr>,
}

/// `@Export` 条目: 值或类型.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportItem {
    Value(Spanned<Name>),
    Type(Spanned<Name>),
}

/// `@Use` 条目: 导入或重命名.
#[derive(Debug, Clone, PartialEq)]
pub enum UseItem {
    Value(Spanned<Name>),
    Rename {
        from: Spanned<Name>,
        to: Spanned<Name>,
    },
    Type(Spanned<Name>),
    TypeRename {
        from: Spanned<Name>,
        to: Spanned<Name>,
    },
}

/// `@Match` 分支: `(模式, 结果)`.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchArm {
    pub pattern: Pattern,
    pub body: Expr,
}

/// 构造器模式: `[类型/]构造器[字段绑定, ...]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Pattern {
    /// 省略类型时由被匹配值的类型推断.
    pub qualifier: Option<Spanned<Name>>,
    /// 变体名; None 为通配模式, 匹配任意变体且不绑定字段.
    pub variant: Option<Spanned<Name>>,
    /// 字段绑定为变量名或 `_`, 仅用于 `@Match`.
    pub fields: Vec<PatternField>,
}

/// 模式字段: 变量绑定或通配.
#[derive(Debug, Clone, PartialEq)]
pub enum PatternField {
    Bind(Spanned<Name>),
    Wildcard,
}

/// 顶层语句; 语句即表达式, 以 `;` 结尾.
pub type Stmt = Expr;

/// 顶层程序: 以分号结尾的语句序列加可选的尾表达式.
/// 尾表达式省略末尾分号, 其值即程序值. REPL 直接展示, `run` 静默丢弃.
#[derive(Debug, Clone)]
pub struct Program {
    pub stmts: Vec<Stmt>,
    pub tail: Option<Expr>,
}

impl Program {
    /// 全部顶层表达式: 语句在前, 尾表达式最后.
    pub fn exprs(&self) -> impl Iterator<Item = &Expr> {
        self.stmts.iter().chain(self.tail.iter())
    }
}
