//! 诊断渲染.
//!
//! 以 annotate-snippets 为统一出口, 终端错误形态一致.
//! 位置换算统一走 [`Sources`], 渲染本身只做格式编排.
//! 各阶段的错误共用渲染骨架.

use annotate_snippets::{AnnotationKind, Group, Level, Renderer, Snippet};
use ksl_base::source::{Sources, Span};

use crate::error::{KslError, RuntimeError};

/// 把错误渲染为纯文本诊断, 供终端输出.
///
/// 报告首行为 `error[阶段]: 标题`; 标题包含出错名字与具体信息.
/// 高亮出错源码位置.
#[must_use]
pub fn render_error(sources: &Sources, err: &KslError) -> String {
    let note = err.note();
    let phase = err.phase().map(|phase| phase.as_str().to_string());
    if let Some(span) = err.span() {
        render(sources, span, phase, err.title(), note.as_deref())
    } else {
        let title = Level::ERROR.primary_title(err.title());
        let title = match phase {
            Some(phase) => title.id(phase),
            None => title,
        };
        let group = match note {
            Some(note) => Group::with_title(title).element(Level::NOTE.message(note)),
            None => Group::with_title(title),
        };
        Renderer::plain().render(&[group])
    }
}

/// 把任务错误渲染为纯文本诊断; 明确失败不影响进程退出码.
#[must_use]
pub fn render_task_error(sources: &Sources, err: &RuntimeError) -> String {
    let note = Renderer::plain().render(&[Group::with_title(
        Level::NOTE.primary_title("任务失败, 不影响退出码"),
    )]);
    format!("{note}\n{}", render_runtime_error(sources, err))
}

/// 把运行时错误渲染为纯文本诊断, 供终端输出.
///
/// 语言级错误高亮出错源码位置; 内部错误没有阶段, 按有无位置渲染.
#[must_use]
pub fn render_runtime_error(sources: &Sources, err: &RuntimeError) -> String {
    match err {
        RuntimeError::Runtime(err) => render_error(sources, err),
        // 退出不是错误; 命令行先行拦截.
        RuntimeError::Exit(code) => Renderer::plain().render(&[Group::with_title(
            Level::NOTE.primary_title(format!("程序以退出码 {code} 退出")),
        )]),
        RuntimeError::BrokenPipe => Renderer::plain()
            .render(&[Group::with_title(Level::NOTE.primary_title("输出流已关闭"))]),
    }
}

/// 错误共用的渲染骨架: 标题加带高亮的源码切片.
///
/// 源码取整个文件, 行号从第 1 行开始计数.
fn render(
    sources: &Sources,
    span: Span,
    code: Option<String>,
    title: String,
    note: Option<&str>,
) -> String {
    let line_start = 1;
    let title = Level::ERROR.primary_title(title);
    let title = match code {
        Some(code) => title.id(code),
        None => title,
    };
    let group = title.element(
        Snippet::source(sources.text(span.source))
            .path(sources.name(span.source))
            .line_start(line_start)
            .annotation(AnnotationKind::Primary.span(span.start()..span.end())),
    );
    let group = match note {
        Some(note) => group.element(Level::NOTE.message(note)),
        None => group,
    };
    let report = [group];
    Renderer::plain().render(&report)
}
