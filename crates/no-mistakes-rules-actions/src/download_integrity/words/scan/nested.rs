//! The extra reading a rule that follows nested commands asks for. It takes
//! `<(...)`, `>(...)`, and backticks as part of one word, so their commands are
//! judged from the nested body only, records the substitutions inside `${...}`
//! and `$((...))`, and removes the backslash escapes of double quotes, so a
//! quoted `-c` script is the text its shell receives.

use super::super::expansion::take_expansion;
use super::super::{command_at, next_substitution, parse, Dialect};
use super::Scan;

impl Scan<'_> {
    /// Inside double quotes, `\"`, `\$`, `` \` `` and `\\` stand for the second
    /// character. A backslash before a newline stays, to keep the line count.
    pub(super) fn double_quote_escape(&mut self, ch: char) -> bool {
        if !self.nested || self.quoting != Some('"') || ch != '\\' {
            return false;
        }
        let Some(&next @ ('"' | '$' | '`' | '\\')) = self.chars.get(self.index + 1) else {
            return false;
        };
        self.word.push(next);
        self.index += 2;
        true
    }

    pub(super) fn process_substitution(&mut self) -> bool {
        if !self.nested || !matches!(self.chars[self.index..], ['<' | '>', '(', ..]) {
            return false;
        }
        if self.word.is_empty() {
            self.word_line = self.line;
        }
        let (start, line) = (self.index + 2, self.line);
        let (next, terminated) =
            take_expansion(self.chars, self.index, &mut self.word, &mut self.line);
        if terminated {
            let body: String = self.chars[start..next - 1].iter().collect();
            self.process_substitutions.push(start);
            self.substitutions.push((line, start, body));
        } else {
            self.unterminated_substitution = true;
        }
        self.index = next;
        true
    }

    /// The body of backticks read one by one, up to the closing one here. It is
    /// no substitution when the shell may take backticks as escapes.
    pub(super) fn closed_backticks(&mut self, start: usize, line: usize) {
        if self.dialect.reads_backticks() {
            let body: String = self.chars[start..self.index].iter().collect();
            self.substitutions.push((line, start, body));
        }
    }

    /// The body of a `$(...)`.
    pub(super) fn dollar_body(&mut self, line: usize, start: usize, body: String) {
        if self.dialect.reads_substitutions() {
            self.substitutions.push((line, start, body));
        }
    }

    /// Take a whole backtick substitution. A lone `echo` or `printf` is left to
    /// the ordinary reading, which sees the URL it prints as an argument.
    pub(super) fn whole_backticks(&mut self) -> bool {
        if self.dialect != Dialect::Bourne || self.in_backticks {
            return false;
        }
        let Some(found) = next_substitution(self.chars, self.index).filter(|found| found.closed)
        else {
            return false;
        };
        if let [command] = parse(&found.body).commands.as_slice() {
            if command_at(&command.words)
                .is_some_and(|(name, _)| matches!(name.as_str(), "echo" | "printf"))
            {
                return false;
            }
        }
        self.current.dynamic = true;
        if self.word.is_empty() {
            self.word_line = self.line;
        }
        let line = self.line;
        for ch in &self.chars[self.index..found.next] {
            self.word.push(*ch);
            self.line += usize::from(*ch == '\n');
        }
        self.substitutions.push((line, found.start, found.body));
        self.index = found.next;
        true
    }

    /// The substitutions inside the `${...}` or `$((...))` that ends at `next`.
    pub(super) fn record_inner(&mut self, mut at: usize, next: usize, mut line: usize) {
        if self.dialect != Dialect::Bourne {
            return;
        }
        let chars = &self.chars[..next];
        let mut seen = at;
        while let Some(found) = next_substitution(chars, at) {
            line += chars[seen..found.start]
                .iter()
                .filter(|ch| **ch == '\n')
                .count();
            seen = found.start;
            at = found.next;
            if found.closed {
                self.substitutions.push((line, found.start, found.body));
            }
        }
    }
}
