//! 单行编辑的按键处理.
//!
//! 只处理行缓冲的编辑动作. 历史, 高亮, 多行与粘贴由调用方在外层处理.

use super::line::Line;
use super::sys::{KeyCode, KeyEvent, KeyModifiers};

/// 一次按键对行编辑的处置.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineAction {
    /// 行内容已更新, 调用方重绘.
    Continue,
    /// 接受当前行.
    Accept,
    /// 用户中断, 例如 Ctrl-C.
    Interrupt,
    /// 空行上的 Ctrl-D.
    Eof,
    /// 清屏并重绘, 例如 Ctrl-L.
    Clear,
}

/// 公共键位处理所需的编辑目标.
///
/// 只包含键位映射使用的操作.
/// 多行拆分, 焦点转移, 历史与高亮仍由 `Buffer` 或 REPL 外层处理.
/// `Line` 与 `Buffer` 通过实现本 trait 共享同一份键位映射.
pub trait KeyTarget {
    fn insert_char(&mut self, c: char);
    fn backspace(&mut self);
    fn delete(&mut self);
    fn move_left(&mut self);
    fn move_right(&mut self);
    fn move_home(&mut self);
    fn move_end(&mut self);
    fn kill_to_end(&mut self) -> String;
    fn kill_to_start(&mut self) -> String;
    fn kill_previous_word(&mut self) -> String;
    fn yank(&mut self, text: &str);
    fn ctrl_d(&mut self) -> LineAction;
}

/// 公共键位映射; 编辑目标只提供文本与光标的差异.
///
/// `kill` 保存最近一次剪切的文本, Ctrl-Y 将其插回.
pub fn handle_key<T: KeyTarget>(
    target: &mut T,
    kill: &mut String,
    key: KeyEvent,
) -> LineAction {
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
    let alt = key.modifiers.contains(KeyModifiers::ALT);
    match key.code {
        KeyCode::Enter => return LineAction::Accept,
        KeyCode::Backspace => target.backspace(),
        KeyCode::Delete => target.delete(),
        KeyCode::Left => target.move_left(),
        KeyCode::Right => target.move_right(),
        KeyCode::Home => target.move_home(),
        KeyCode::End => target.move_end(),
        KeyCode::Char('a') if ctrl => target.move_home(),
        KeyCode::Char('e') if ctrl => target.move_end(),
        KeyCode::Char('b') if ctrl => target.move_left(),
        KeyCode::Char('f') if ctrl => target.move_right(),
        KeyCode::Char('k') if ctrl => *kill = target.kill_to_end(),
        KeyCode::Char('u') if ctrl => *kill = target.kill_to_start(),
        KeyCode::Char('w') if ctrl => *kill = target.kill_previous_word(),
        KeyCode::Char('y') if ctrl => {
            let text = kill.clone();
            target.yank(&text);
        },
        KeyCode::Char('d') if ctrl => return target.ctrl_d(),
        KeyCode::Char('c') if ctrl => return LineAction::Interrupt,
        KeyCode::Char('l') if ctrl => return LineAction::Clear,
        KeyCode::Char('h') if ctrl => target.backspace(),
        KeyCode::Char('j' | 'm') if ctrl => return LineAction::Accept,
        KeyCode::Char(_) if ctrl || alt => return LineAction::Continue,
        KeyCode::Char(c) => target.insert_char(c),
        // Tab 不插入空白, 也不触发补全; 粘贴内容中的 tab 仍按文本处理,
        // 绘制时展开为制表位.
        _ => {},
    }
    LineAction::Continue
}

impl KeyTarget for Line {
    fn insert_char(&mut self, c: char) {
        Line::insert_char(self, c);
    }

    fn backspace(&mut self) {
        Line::backspace(self);
    }

    fn delete(&mut self) {
        Line::delete(self);
    }

    fn move_left(&mut self) {
        Line::move_left(self);
    }

    fn move_right(&mut self) {
        Line::move_right(self);
    }

    fn move_home(&mut self) {
        Line::move_home(self);
    }

    fn move_end(&mut self) {
        Line::move_end(self);
    }

    fn kill_to_end(&mut self) -> String {
        Line::kill_to_end(self)
    }

    fn kill_to_start(&mut self) -> String {
        Line::kill_to_start(self)
    }

    fn kill_previous_word(&mut self) -> String {
        Line::kill_previous_word(self)
    }

    fn yank(&mut self, text: &str) {
        Line::yank(self, text);
    }

    fn ctrl_d(&mut self) -> LineAction {
        if self.is_empty() {
            LineAction::Eof
        } else {
            Line::delete(self);
            LineAction::Continue
        }
    }
}
