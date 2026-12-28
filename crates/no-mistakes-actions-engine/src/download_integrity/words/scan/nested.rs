//! The extra reading a rule that follows nested commands asks for. It takes
//! `<(...)`, `>(...)`, and backticks as part of one word, so their commands are
//! judged from the nested body only, records the substitutions inside `${...}`
//! and `$((...))`, and removes the backslash escapes of double quotes, so a
//! quoted `-c` script is the text its shell receives.
//!
//! This stays in the hand-written reader because it also serves shells and
//! scripts that `tree-sitter-bash` cannot parse, and several rules share it.
//! Moving Bourne steps to the grammar is #8907.

use super::super::expansion::take_expansion;
use super::super::shell_syntax::unescape_quoted;
use super::super::{command_at, next_substitution, parse, Dialect};
use super::Scan;

impl Scan<'_> {
    /// Inside double quotes, `\"`, `\$`, `` \` `` and `\\` stand for the second
    /// character. A backslash before a newline stays, to keep the line count.
    pub(super) fn double_quote_escape(&mut self, ch: char) -> bool {
        if !self.nested || self.dialect.literal_backslash() {
            return false;
        }
        if self.quoting != Some('"') || ch != '\\' {
            return false;
        }
        let Some(&next @ ('"' | '$' | '`' | '\\')) = self.chars.get(self.index + 1) else {
            return false;
        };
        self.word.push(next);
        self.index += 2;
        true
    }

    /// Whether `ch` here is literal text, not the start of an expansion. Before
    /// `$(`, PowerShell escapes with a backtick, and a backslash is a character.
    pub(super) fn escaped_expansion(&self, ch: char) -> bool {
        let next = self.chars.get(self.index + 1);
        if self.dialect != Dialect::PowerShell || ch != '$' || next != Some(&'(') {
            return self.escaped();
        }
        let before = self.chars[..self.index].iter().rev();
        before.take_while(|ch| **ch == '`').count() % 2 == 1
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
            let body = self.backtick_body(start, self.index);
            self.substitutions.push((line, start, body));
        }
    }

    /// The text of a backtick body. Inside `"…"`, Bash unescapes `\"` before it
    /// runs it.
    fn backtick_body(&self, start: usize, end: usize) -> String {
        let raw = &self.chars[start..end];
        if self.quoting == Some('"') && !self.dialect.literal_backslash() {
            unescape_quoted(raw)
        } else {
            raw.iter().collect()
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
        // An unquoted exec operand can disappear on Bash even when the
        // runner is unknown. Keep its bytes together without treating the
        // body as an executed command on a possible PowerShell runner.
        let exec_arg = self.quoting.is_none()
            && self
                .current
                .words
                .first()
                .is_some_and(|word| word.text == "exec");
        let possible_bash = exec_arg && self.dialect == Dialect::AnyRunner;
        if self.in_backticks || (self.dialect != Dialect::Bourne && !possible_bash) {
            return false;
        }
        let Some(found) = next_substitution(self.chars, self.index).filter(|found| found.closed)
        else {
            return false;
        };
        if let [command] = parse(&found.body).commands.as_slice() {
            if !exec_arg
                && command_at(&command.words)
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
        let word_at = self.word.len();
        for ch in &self.chars[self.index..found.next] {
            self.word.push(*ch);
            self.line += usize::from(*ch == '\n');
        }
        if self.quoting.is_none() {
            self.word_quotes.substitution_bytes += self.word.len() - word_at;
        }
        let body = if self.quoting == Some('"') {
            self.backtick_body(found.start, found.next - 1)
        } else {
            found.body
        };
        if self.dialect.reads_backticks() {
            self.substitutions.push((line, found.start, body));
        }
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
