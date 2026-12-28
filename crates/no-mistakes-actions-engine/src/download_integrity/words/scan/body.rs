//! The `( ... )` of a `name() (...)` body or plain subshell: its parentheses
//! are syntax, not part of its first command or last argument.

use super::header::opening;
use super::Scan;
use crate::download_integrity::words::Word;

/// What is open inside a function body or subshell, outermost first.
pub(super) enum Open {
    Body(usize),
    Paren,
    /// A `case`: a `)` with nothing opened since ends one of its patterns.
    Case,
}

impl Scan<'_> {
    /// Returns whether `ch` was read here, as part of a header, body, or subshell.
    pub(super) fn body_paren(&mut self, ch: char) -> bool {
        if !matches!(ch, '(' | ')') || self.escaped() {
            return false;
        }
        if ch == '(' {
            let starts_group = self.word.is_empty()
                && !self.word_quoted
                && !self.redirect_operand
                && self.chars.get(self.index + 1) != Some(&'(')
                && (self.header_open || opening(&self.current.words) == self.current.words.len());
            if !starts_group {
                if !self.open.is_empty() {
                    self.open.push(Open::Paren);
                }
                return false;
            }
            // `function f ()`: an empty pair belongs to the header, and the
            // body comes later.
            if self.header_open {
                if let Some(close) = self.empty_pair() {
                    self.index = close + 1;
                    return true;
                }
                self.header_open = false;
            }
            self.open.push(Open::Body(self.commands.len()));
            self.index += 1;
            return true;
        }
        if self.word == "esac" {
            self.flush_word();
        }
        match self.open.last() {
            Some(&Open::Body(first)) => {
                self.open.pop();
                self.flush_word();
                // The last command is still pending until its separator. Keep
                // the earlier end of any nested subshell already closed.
                for command in self.commands[first..]
                    .iter_mut()
                    .chain(std::iter::once(&mut self.current))
                {
                    if command.redirected_output {
                        command.shell_end.get_or_insert(self.index + 1);
                    }
                }
                self.index += 1;
                true
            }
            Some(Open::Paren) => {
                self.open.pop();
                false
            }
            Some(Open::Case) | None => false,
        }
    }

    /// The `)` that follows the `(` here with only blanks between.
    fn empty_pair(&self) -> Option<usize> {
        let after = self.index + 1;
        let blanks = self.chars[after..]
            .iter()
            .take_while(|ch| matches!(ch, ' ' | '\t'))
            .count();
        (self.chars.get(after + blanks) == Some(&')')).then_some(after + blanks)
    }

    /// Follow `case` and `esac` in a body, after the unquoted word just added.
    pub(super) fn track_case(&mut self) {
        if self.open.is_empty() {
            return;
        }
        // A command starts here, or right after a `case` pattern.
        let starts = |before: &[Word]| {
            opening(before) == before.len()
                || before.last().is_some_and(|word| word.text.ends_with(')'))
        };
        match self.current.words.as_slice() {
            [before @ .., keyword, _, last]
                if keyword.text == "case" && last.text == "in" && starts(before) =>
            {
                self.open.push(Open::Case);
            }
            [before @ .., last] if last.text == "esac" && starts(before) => {
                if matches!(self.open.last(), Some(Open::Case)) {
                    self.open.pop();
                }
            }
            _ => {}
        }
    }
}
