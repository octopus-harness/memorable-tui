use crossterm::event::KeyCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputMode {
    Insert,
    Normal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PendingOp {
    Delete,
    Replace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextInput {
    pub value: String,
    /// Character index (0..=self.char_len())
    pub cursor: usize,
    pub mode: InputMode,
    pub pending_op: Option<PendingOp>,
}

impl Default for TextInput {
    fn default() -> Self {
        Self::new("")
    }
}

impl TextInput {
    pub fn new(value: impl Into<String>) -> Self {
        let value = value.into();
        let cursor = value.chars().count();
        Self {
            value,
            cursor,
            mode: InputMode::Insert,
            pending_op: None,
        }
    }

    pub fn as_str(&self) -> &str {
        &self.value
    }

    pub fn char_len(&self) -> usize {
        self.value.chars().count()
    }

    fn byte_index(&self, char_idx: usize) -> usize {
        self.value
            .char_indices()
            .nth(char_idx)
            .map(|(i, _)| i)
            .unwrap_or(self.value.len())
    }

    fn clamp_cursor(&mut self) {
        let len = self.char_len();
        if self.cursor > len {
            self.cursor = len;
        }
    }

    fn insert_char(&mut self, c: char) {
        let idx = self.byte_index(self.cursor);
        self.value.insert(idx, c);
        self.cursor += 1;
    }

    fn delete_char_before(&mut self) {
        if self.cursor == 0 {
            return;
        }
        let start = self.byte_index(self.cursor - 1);
        let end = self.byte_index(self.cursor);
        self.value.replace_range(start..end, "");
        self.cursor -= 1;
    }

    fn delete_char_at(&mut self) {
        let len = self.char_len();
        if self.cursor >= len {
            return;
        }
        let start = self.byte_index(self.cursor);
        let end = self.byte_index(self.cursor + 1);
        self.value.replace_range(start..end, "");
        self.clamp_cursor();
    }

    fn replace_char_at(&mut self, c: char) {
        let len = self.char_len();
        if self.cursor >= len {
            return;
        }
        let start = self.byte_index(self.cursor);
        let end = self.byte_index(self.cursor + 1);
        let mut buf = [0u8; 4];
        let s = c.encode_utf8(&mut buf);
        self.value.replace_range(start..end, s);
    }

    fn next_word_pos(&self) -> usize {
        let chars: Vec<char> = self.value.chars().collect();
        let len = chars.len();
        let mut i = self.cursor;
        if i >= len {
            return len;
        }
        if !chars[i].is_whitespace() {
            while i < len && !chars[i].is_whitespace() {
                i += 1;
            }
        }
        while i < len && chars[i].is_whitespace() {
            i += 1;
        }
        i
    }

    fn prev_word_pos(&self) -> usize {
        let chars: Vec<char> = self.value.chars().collect();
        if self.cursor == 0 || chars.is_empty() {
            return 0;
        }
        let mut i = self.cursor.min(chars.len());
        i -= 1;
        while i > 0 && chars[i].is_whitespace() {
            i -= 1;
        }
        while i > 0 && !chars[i - 1].is_whitespace() {
            i -= 1;
        }
        i
    }

    fn delete_range(&mut self, start_char: usize, end_char: usize) {
        if start_char >= end_char {
            return;
        }
        let start = self.byte_index(start_char);
        let end = self.byte_index(end_char);
        self.value.replace_range(start..end, "");
        self.cursor = start_char;
        self.clamp_cursor();
    }

    /// Handles a key event. Returns `true` if the key was consumed by the input,
    /// or `false` if the caller should handle it (e.g. `Enter`, `Tab`, or `Esc` in Normal mode).
    pub fn handle_key(&mut self, key: KeyCode) -> bool {
        match self.mode {
            InputMode::Insert => match key {
                KeyCode::Esc => {
                    self.mode = InputMode::Normal;
                    self.pending_op = None;
                    if self.cursor > 0 && self.cursor == self.char_len() {
                        self.cursor -= 1;
                    }
                    true
                }
                KeyCode::Left => {
                    self.cursor = self.cursor.saturating_sub(1);
                    true
                }
                KeyCode::Right => {
                    if self.cursor < self.char_len() {
                        self.cursor += 1;
                    }
                    true
                }
                KeyCode::Home => {
                    self.cursor = 0;
                    true
                }
                KeyCode::End => {
                    self.cursor = self.char_len();
                    true
                }
                KeyCode::Backspace => {
                    self.delete_char_before();
                    true
                }
                KeyCode::Delete => {
                    self.delete_char_at();
                    true
                }
                KeyCode::Char(c) => {
                    self.insert_char(c);
                    true
                }
                _ => false,
            },
            InputMode::Normal => {
                if let Some(op) = self.pending_op.take() {
                    match op {
                        PendingOp::Replace => match key {
                            KeyCode::Char(c) => {
                                self.replace_char_at(c);
                                true
                            }
                            KeyCode::Esc => true,
                            _ => true,
                        },
                        PendingOp::Delete => match key {
                            KeyCode::Char('d') => {
                                self.value.clear();
                                self.cursor = 0;
                                true
                            }
                            KeyCode::Char('w') => {
                                let end = self.next_word_pos();
                                self.delete_range(self.cursor, end);
                                true
                            }
                            KeyCode::Char('b') => {
                                let start = self.prev_word_pos();
                                self.delete_range(start, self.cursor);
                                true
                            }
                            KeyCode::Char('$') | KeyCode::End => {
                                let len = self.char_len();
                                self.delete_range(self.cursor, len);
                                true
                            }
                            KeyCode::Char('0') | KeyCode::Home => {
                                self.delete_range(0, self.cursor);
                                true
                            }
                            _ => true,
                        },
                    }
                } else {
                    match key {
                        KeyCode::Esc => false,
                        KeyCode::Char('i') => {
                            self.mode = InputMode::Insert;
                            true
                        }
                        KeyCode::Char('a') => {
                            if self.cursor < self.char_len() {
                                self.cursor += 1;
                            }
                            self.mode = InputMode::Insert;
                            true
                        }
                        KeyCode::Char('I') => {
                            self.cursor = 0;
                            self.mode = InputMode::Insert;
                            true
                        }
                        KeyCode::Char('A') => {
                            self.cursor = self.char_len();
                            self.mode = InputMode::Insert;
                            true
                        }
                        KeyCode::Char('h') | KeyCode::Left => {
                            self.cursor = self.cursor.saturating_sub(1);
                            true
                        }
                        KeyCode::Char('l') | KeyCode::Right => {
                            if self.cursor < self.char_len() {
                                self.cursor += 1;
                            }
                            true
                        }
                        KeyCode::Char('0') | KeyCode::Home => {
                            self.cursor = 0;
                            true
                        }
                        KeyCode::Char('$') | KeyCode::End => {
                            let len = self.char_len();
                            self.cursor = if len > 0 { len - 1 } else { 0 };
                            true
                        }
                        KeyCode::Char('w') => {
                            self.cursor = self.next_word_pos();
                            true
                        }
                        KeyCode::Char('b') => {
                            self.cursor = self.prev_word_pos();
                            true
                        }
                        KeyCode::Char('x') | KeyCode::Delete => {
                            self.delete_char_at();
                            true
                        }
                        KeyCode::Char('D') => {
                            let len = self.char_len();
                            self.delete_range(self.cursor, len);
                            true
                        }
                        KeyCode::Char('r') => {
                            self.pending_op = Some(PendingOp::Replace);
                            true
                        }
                        KeyCode::Char('d') => {
                            self.pending_op = Some(PendingOp::Delete);
                            true
                        }
                        _ => false,
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_and_cursor_movement() {
        let mut ti = TextInput::new("hllo");
        ti.handle_key(KeyCode::Home);
        ti.handle_key(KeyCode::Right);
        ti.handle_key(KeyCode::Char('e'));
        assert_eq!(ti.as_str(), "hello");
        assert_eq!(ti.cursor, 2);

        ti.handle_key(KeyCode::End);
        assert_eq!(ti.cursor, 5);
        ti.handle_key(KeyCode::Left);
        ti.handle_key(KeyCode::Delete);
        assert_eq!(ti.as_str(), "hell");
    }

    #[test]
    fn test_vim_mode_switching_and_navigation() {
        let mut ti = TextInput::new("one two three");
        // Esc -> Normal mode
        assert!(ti.handle_key(KeyCode::Esc));
        assert_eq!(ti.mode, InputMode::Normal);
        // Esc in Normal mode returns false so modal can close
        assert!(!ti.handle_key(KeyCode::Esc));

        ti.handle_key(KeyCode::Char('0'));
        assert_eq!(ti.cursor, 0);

        ti.handle_key(KeyCode::Char('w'));
        assert_eq!(ti.cursor, 4); // 't' in "two"

        ti.handle_key(KeyCode::Char('w'));
        assert_eq!(ti.cursor, 8); // 't' in "three"

        ti.handle_key(KeyCode::Char('b'));
        assert_eq!(ti.cursor, 4);

        ti.handle_key(KeyCode::Char('$'));
        assert_eq!(ti.cursor, 12); // 'e'

        ti.handle_key(KeyCode::Char('a'));
        assert_eq!(ti.mode, InputMode::Insert);
        assert_eq!(ti.cursor, 13);
        ti.handle_key(KeyCode::Char('!'));
        assert_eq!(ti.as_str(), "one two three!");
    }

    #[test]
    fn test_vim_editing_motions() {
        let mut ti = TextInput::new("alpha beta gamma");
        ti.handle_key(KeyCode::Esc);
        ti.handle_key(KeyCode::Char('0'));

        // r + char
        ti.handle_key(KeyCode::Char('r'));
        ti.handle_key(KeyCode::Char('A'));
        assert_eq!(ti.as_str(), "Alpha beta gamma");

        // x
        ti.handle_key(KeyCode::Char('x'));
        assert_eq!(ti.as_str(), "lpha beta gamma");

        // dw
        ti.handle_key(KeyCode::Char('d'));
        ti.handle_key(KeyCode::Char('w'));
        assert_eq!(ti.as_str(), "beta gamma");

        // D (delete to end)
        ti.handle_key(KeyCode::Char('w'));
        ti.handle_key(KeyCode::Char('D'));
        assert_eq!(ti.as_str(), "beta ");

        // dd (delete line)
        ti.handle_key(KeyCode::Char('d'));
        ti.handle_key(KeyCode::Char('d'));
        assert_eq!(ti.as_str(), "");
        assert_eq!(ti.cursor, 0);
    }

    #[test]
    fn test_vim_d_zero_and_db() {
        let mut ti = TextInput::new("hello world");
        ti.handle_key(KeyCode::Esc);
        ti.handle_key(KeyCode::Char('0'));
        ti.handle_key(KeyCode::Char('w')); // at 'w' (6)
        ti.handle_key(KeyCode::Char('d'));
        ti.handle_key(KeyCode::Char('b'));
        assert_eq!(ti.as_str(), "world");

        ti.handle_key(KeyCode::Char('l'));
        ti.handle_key(KeyCode::Char('l'));
        ti.handle_key(KeyCode::Char('d'));
        ti.handle_key(KeyCode::Char('0'));
        assert_eq!(ti.as_str(), "rld");
    }
}
