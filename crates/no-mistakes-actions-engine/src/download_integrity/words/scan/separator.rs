//! Where one command ends and the next starts: a newline, `;`, `|`, `&&`, and
//! in strict scans `&`.

use super::Scan;
use crate::download_integrity::words::flush_command;

impl Scan<'_> {
    /// Returns whether `ch` was read here, as the end of a command.
    pub(super) fn separator(&mut self, ch: char) -> bool {
        let double_ampersand = ch == '&' && self.chars.get(self.index + 1) == Some(&'&');
        let background = self.strict
            && ch == '&'
            && self
                .index
                .checked_sub(1)
                .is_none_or(|prev| !matches!(self.chars[prev], '>' | '<') || self.escaped_at(prev))
            && self.chars.get(self.index + 1) != Some(&'>')
            && !self.escaped();
        if !matches!(ch, '\n' | ';' | '|') && !double_ampersand && !background {
            return false;
        }
        self.flush_word();
        self.redirect_operand = false;
        let pipe = ch == '|' && self.chars.get(self.index + 1) != Some(&'|');
        let wordless_stage = std::mem::take(&mut self.wordless_stage);
        let continuation = ch == '\n'
            && self.current.pipeline
            && !wordless_stage
            && !self.current.dynamic
            && self.current.words.is_empty();
        self.current.pipeline |= pipe;
        self.current.pipes_to_next = pipe;
        self.current.joins_next = double_ampersand || ch == '|';
        flush_command(&mut self.current, &mut self.commands, wordless_stage);
        self.current.pipeline = pipe || continuation;
        self.current.anchor = self.index + 1;
        if ch == '\n' {
            if !self.pending.is_empty() {
                self.skip_heredocs();
                return true;
            }
            self.line += 1;
        }
        // `&&`, `||`, `|&`, and the `;&` that ends a `case` branch are one operator.
        // With one more `&`, as in `find … \;&& next`, `ch` is an argument, and
        // the two after it are the operator.
        let next = self.chars.get(self.index + 1);
        let joins = double_ampersand
            || (ch == '|' && matches!(next, Some('|' | '&')))
            || (ch == ';' && next == Some(&'&'));
        if joins && self.chars.get(self.index + 2) != Some(&'&') {
            self.index += 1;
        }
        self.index += 1;
        true
    }
}
