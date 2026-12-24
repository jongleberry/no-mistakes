//! The words of a command string and the shell operators between them. No shell
//! parser is used: text built from a template is only partly authored, and a
//! value put into it is one word, whatever it holds.

use super::Element;

#[derive(Default)]
pub(crate) struct ShellWords {
    elements: Vec<Element>,
    word: String,
    quote: Option<char>,
    escaped: bool,
}

impl ShellWords {
    pub(crate) fn of(command: &str) -> Vec<Element> {
        let mut words = Self::default();
        words.authored(command);
        words.finish()
    }

    /// Text written in the source, where operators and quotes count.
    pub(crate) fn authored(&mut self, text: &str) {
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            let escaped = std::mem::take(&mut self.escaped);
            if let Some(quote) = self.quote {
                // A quoted text is still split at whitespace, as words of its own.
                if ch == quote && !escaped {
                    self.quote = None;
                }
                self.escaped = ch == '\\' && quote == '"' && !escaped;
                match ch.is_whitespace() {
                    true => self.end_word(),
                    false => self.word.push(ch),
                }
                continue;
            }
            // A backslash at the end of a line continues it.
            if escaped && ch == '\n' {
                self.word.pop();
                self.end_word();
                continue;
            }
            let redirect = self.word.ends_with(['>', '<']);
            let operator = !escaped
                && match ch {
                    ';' | '\n' => true,
                    '|' => !redirect,
                    '&' => !redirect && chars.peek() != Some(&'>'),
                    _ => false,
                };
            if operator {
                self.end_word();
                self.elements.push(Element::Operator);
            } else if ch.is_whitespace() {
                self.end_word();
            } else {
                self.escaped = ch == '\\' && !escaped;
                if matches!(ch, '"' | '\'') && !escaped {
                    self.quote = Some(ch);
                }
                self.word.push(ch);
            }
        }
    }

    /// A value put into the command, which the shell does not read again.
    pub(crate) fn value(&mut self, text: &str) {
        self.word.push_str(text);
    }

    pub(crate) fn finish(mut self) -> Vec<Element> {
        self.end_word();
        self.elements
    }

    fn end_word(&mut self) {
        if !self.word.is_empty() {
            let word = std::mem::take(&mut self.word);
            self.elements.push(Element::Word(word));
        }
    }
}
