mod flush;
mod variadic;
use super::super::expansion::{take_expansion, ANSI_C};
use super::super::push_char;
use super::super::shell_syntax::{
    is_ansi_c_start, is_dollar_expansion_starter, is_escaped, quoted_reference_len,
    quoted_special_len,
};
use super::Scan;
pub(in crate::download_integrity::words) use variadic::is_braced_variadic;

impl Scan<'_> {
    pub(super) fn quoted(&mut self, ch: char) -> bool {
        let Some(quote) = self.quoting else {
            return false;
        };
        if self.double_quote_escape(ch) || quote == '"' && self.expansion(ch) {
            return true;
        }
        if quote == ANSI_C && ch == '\\' && self.index + 1 < self.chars.len() {
            for escaped in [ch, self.chars[self.index + 1]] {
                push_char(&mut self.word, &mut self.word_line, self.line, escaped);
            }
            if self.chars[self.index + 1] == '\n' {
                self.line += 1;
            }
            self.index += 2;
            return true;
        }
        // Only `"…"` has escapes here: a backslash in `'…'` is literal.
        if (ch == quote && !(quote == '"' && self.quote_escaped()))
            || (quote == ANSI_C && ch == '\'')
        {
            self.quoting = None;
        } else {
            self.word_quotes.kept(quote, self.chars, self.index);
            push_char(&mut self.word, &mut self.word_line, self.line, ch);
            if ch == '\n' {
                self.line += 1;
            }
        }
        self.index += 1;
        true
    }

    pub(super) fn start_quote(&mut self, ch: char) -> bool {
        if (ch != '\'' && ch != '"') || self.quote_escaped() {
            return false;
        }
        if self.word.is_empty() && !self.word_quoted {
            self.word_line = self.line;
        }
        let ansi_c = ch == '\'' && is_ansi_c_start(self.chars, self.index);
        self.quoting = Some(if ansi_c { ANSI_C } else { ch });
        self.word_quotes.empty_fragment |= self.chars.get(self.index + 1) == Some(&ch);
        self.word_quoted = true;
        self.index += 1;
        true
    }

    fn record_parameter(&mut self, reference: Option<(usize, usize)>) {
        if let Some(reference) = reference {
            self.word_parameter_expansions.push(reference);
        } else if self.quoting.is_none()
            && matches!(self.chars.get(self.index + 1), Some('*' | '@' | '!'))
        {
            self.word_quotes.substitution_bytes += 2;
        }
    }

    pub(super) fn expansion(&mut self, ch: char) -> bool {
        if self.escaped_expansion(ch) {
            return false;
        }
        if ch == '`' || (ch == '$' && is_dollar_expansion_starter(self.chars.get(self.index + 1))) {
            self.word_quotes.expansion(self.quoting);
            self.word_expansion_may_split |= self.quoting.is_none();
        }
        if self.quoted_variadics
            && self.quoting == Some('"')
            && ch == '$'
            && self.chars.get(self.index + 1) == Some(&'@')
        {
            self.word_expansion_may_split = true;
        }
        let reference = (ch == '$')
            .then(|| quoted_reference_len(&self.chars[self.index + 1..]))
            .flatten()
            .or_else(|| quoted_special_len(self.quoting, ch, self.chars.get(self.index + 1)))
            .map(|len| (self.word.len(), len));
        if ch == '$' {
            self.record_parameter(reference);
        }
        if self.quoting.is_none() {
            self.word_bare_expansion = self.word_bare_expansion.or(reference);
        } else {
            self.word_quoted_expansion = self.word_quoted_expansion.or(reference);
        }
        if ch == '`' {
            if self.whole_backticks() {
                return true;
            }
            self.current.dynamic = true;
            if let Some((start, start_line)) = self.backtick_start.take() {
                self.closed_backticks(start, start_line);
            } else {
                self.backtick_start = Some((self.index + 1, self.line));
            }
            self.in_backticks = !self.in_backticks;
        }
        if ch != '$' || !matches!(self.chars.get(self.index + 1), Some(&'(' | &'{')) {
            return false;
        }
        let open = self.chars[self.index + 1];
        self.current.dynamic |= open == '(' || self.quoting != Some('"') || reference.is_none();
        if self.word.is_empty() {
            self.word_line = self.line;
        }
        let body_start = self.index + 2;
        let body_line = self.line;
        let word_at = self.word.len();
        let (next, terminated) =
            take_expansion(self.chars, self.index, &mut self.word, &mut self.line);
        if open == '{' {
            let range = (word_at, self.word.len() - word_at);
            if !self.word_parameter_expansions.contains(&range) {
                self.word_parameter_expansions.push(range);
            }
        }
        if self.quoting.is_some() {
            let text = &self.word[word_at..];
            if self.quoted_variadics && self.quoting == Some('"') && open == '{' {
                self.word_expansion_may_split |= is_braced_variadic(text, &self.word[..word_at]);
            }
            let len = text.len();
            self.word_quoted_expansion = self.word_quoted_expansion.or(Some((word_at, len)));
        }
        if !terminated {
            self.unterminated_substitution = true;
        } else if open == '(' && self.chars.get(body_start) != Some(&'(') {
            let body: String = self.chars[body_start..next - 1].iter().collect();
            if self.quoting.is_none() {
                self.word_quotes.substitution_bytes += self.word.len() - word_at;
            }
            self.dollar_body(body_line, body_start, body);
        } else {
            self.record_inner(body_start, next, body_line);
        }
        self.index = next;
        true
    }

    pub(super) fn whitespace(&mut self, ch: char) -> bool {
        if !ch.is_whitespace() {
            return false;
        }
        self.flush_word();
        self.index += 1;
        true
    }

    pub(super) fn escaped(&self) -> bool {
        self.escaped_at(self.index)
    }

    pub(super) fn escaped_at(&self, index: usize) -> bool {
        is_escaped(self.chars, index)
    }

    /// The quote character here is escaped, in a shell where `\` can do that.
    fn quote_escaped(&self) -> bool {
        !self.dialect.literal_backslash() && self.escaped()
    }
}
