//! 单行缓冲区; 光标始终落在字素边界.
//!
//! 不保存多行: 续行由外层追加到固定前缀.
//! 本层只处理一条逻辑行, 光标位置与重绘均以该行为准.

use unicode_segmentation::UnicodeSegmentation;

/// 单行文本缓冲; 光标始终位于字素边界.
pub struct Line {
    text: String,
    /// 字节偏移, 始终是字素边界.
    cursor: usize,
}

impl Line {
    /// 建立空行, 光标位于行首.
    #[must_use]
    pub fn new() -> Self {
        Self {
            text: String::new(),
            cursor: 0,
        }
    }

    /// 当前文本.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// 光标的字节偏移; 始终位于字素边界.
    #[must_use]
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// 文本是否为空.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// 清空文本, 光标移到行首.
    pub fn clear(&mut self) {
        self.text.clear();
        self.cursor = 0;
    }

    /// 替换全部文本, 光标移到末尾.
    pub fn set_text(&mut self, text: String) {
        self.text = text;
        self.cursor = self.text.len();
    }

    /// 在光标处插入字符, 光标移到该字符之后.
    pub fn insert_char(&mut self, c: char) {
        self.text.insert(self.cursor, c);
        self.cursor = next_boundary(&self.text, self.cursor);
    }

    /// 在光标处插入文本, 光标移到插入内容之后.
    pub fn insert_str(&mut self, text: &str) {
        self.text.insert_str(self.cursor, text);
        self.cursor += text.len();
        self.cursor = next_boundary(&self.text, self.cursor);
    }

    /// 在光标处插入文本, 光标位置不变. 合并行时使用, 光标留在合并点.
    pub fn insert_str_keep_cursor(&mut self, text: &str) {
        self.text.insert_str(self.cursor, text);
    }

    /// 删除光标前一个字素; 已在行首时返回 false.
    pub fn backspace(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        let start = previous_boundary(&self.text, self.cursor);
        self.text.replace_range(start..self.cursor, "");
        self.cursor = start;
        true
    }

    /// 删除光标后一个字素; 已在行尾时返回 false.
    pub fn delete(&mut self) -> bool {
        if self.cursor >= self.text.len() {
            return false;
        }
        let end = next_boundary(&self.text, self.cursor);
        self.text.replace_range(self.cursor..end, "");
        true
    }

    /// 光标左移一个字素; 已在行首时返回 false.
    pub fn move_left(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }
        self.cursor = previous_boundary(&self.text, self.cursor);
        true
    }

    /// 光标右移一个字素; 已在行尾时返回 false.
    pub fn move_right(&mut self) -> bool {
        if self.cursor >= self.text.len() {
            return false;
        }
        self.cursor = next_boundary(&self.text, self.cursor);
        true
    }

    /// 光标移到行首.
    pub fn move_home(&mut self) {
        self.cursor = 0;
    }

    /// 光标移到行尾.
    pub fn move_end(&mut self) {
        self.cursor = self.text.len();
    }

    /// 剪切光标到行尾的文本并返回.
    pub fn kill_to_end(&mut self) -> String {
        let out = self.text[self.cursor..].to_string();
        self.text.truncate(self.cursor);
        out
    }

    /// 剪切行首到光标的文本并返回.
    pub fn kill_to_start(&mut self) -> String {
        let out = self.text[..self.cursor].to_string();
        self.text.drain(..self.cursor);
        self.cursor = 0;
        out
    }

    /// 剪切光标前一个单词及其前面的空白, 返回被剪切的文本.
    pub fn kill_previous_word(&mut self) -> String {
        let mut start = self.cursor;
        let mut chars = self.text[..start].char_indices().rev().peekable();
        while let Some((index, c)) = chars.peek().copied() {
            if c.is_whitespace() {
                start = index;
                chars.next();
            } else {
                break;
            }
        }
        while let Some((index, c)) = chars.peek().copied() {
            if is_word_char(c) {
                start = index;
                chars.next();
            } else {
                break;
            }
        }
        let out = self.text[start..self.cursor].to_string();
        self.text.replace_range(start..self.cursor, "");
        self.cursor = start;
        out
    }

    /// 在光标处插入最近一次剪切的文本.
    pub fn yank(&mut self, text: &str) {
        if !text.is_empty() {
            self.insert_str(text);
        }
    }
}

impl Default for Line {
    fn default() -> Self {
        Self::new()
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn previous_boundary(text: &str, cursor: usize) -> usize {
    text[..cursor]
        .grapheme_indices(true)
        .next_back()
        .map_or(0, |(index, _)| index)
}

fn next_boundary(text: &str, cursor: usize) -> usize {
    text[cursor..]
        .graphemes(true)
        .next()
        .map_or(text.len(), |grapheme| cursor + grapheme.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_by_grapheme() {
        // ASCII 与宽字符都按字素边界编辑.
        let mut line = Line::new();
        line.insert_str("abc");
        assert_eq!(line.cursor(), 3);
        line.backspace();
        assert_eq!(line.text(), "ab");
        line.move_left();
        line.delete();
        assert_eq!(line.text(), "a");

        let mut line = Line::new();
        line.insert_str("中");
        assert_eq!(line.cursor(), 3);
        line.backspace();
        assert_eq!(line.text(), "");

        let mut line = Line::new();
        line.insert_str("e\u{301}");
        assert_eq!(line.cursor(), 3);
        line.backspace();
        assert_eq!(line.text(), "");
    }
}
