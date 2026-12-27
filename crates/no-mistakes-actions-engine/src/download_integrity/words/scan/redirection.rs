use super::Scan;
use crate::command_lex::heredoc::{self as shell_heredoc, Document, Operator};

impl Scan<'_> {
    pub(super) fn redirection(&mut self) -> bool {
        let remaining = &self.chars[self.index..];
        if !matches!(remaining.first(), Some('<' | '>' | '&')) || self.escaped() {
            return false;
        }
        if self.process_substitution() {
            return true;
        }
        if let Some(opener) = shell_heredoc::operator(remaining, false) {
            self.flush_before_redirect();
            self.current.redirected = true;
            self.wordless_stage = true;
            let operand = self.index + opener.width();
            match opener {
                Operator::HereString => {
                    self.redirect_operand = true;
                    self.index = operand;
                }
                Operator::Document { strip_tabs } => {
                    let (delimiter, width, quoted) =
                        shell_heredoc::char_delimiter_quoted(&self.chars[operand..]);
                    let end = operand + width;
                    self.heredoc_ranges.push(self.index..end);
                    let document = Document {
                        delimiter,
                        strip_tabs,
                    };
                    self.pending.push((document, quoted, self.index));
                    self.index = end;
                }
            }
            return true;
        }
        let length = match remaining {
            ['&', '>', '>', ..] => 3,
            ['&', '>', ..] | ['>', '>' | '&' | '|', ..] | ['<', '>' | '&', ..] => 2,
            ['<' | '>', ..] => 1,
            _ => return false,
        };
        self.current.redirected_output |= remaining[..length].contains(&'>');
        if remaining[0] == '&' {
            self.flush_word();
        } else {
            self.flush_before_redirect();
        }
        self.redirect_operand = true;
        self.wordless_stage = true;
        self.current.redirected = true;
        self.index += length;
        true
    }

    fn flush_before_redirect(&mut self) {
        if !self.redirect_operand
            && !self.word_quoted
            && self.word.bytes().all(|byte| byte.is_ascii_digit())
        {
            self.discard_word();
        } else {
            self.flush_word();
        }
    }
}
