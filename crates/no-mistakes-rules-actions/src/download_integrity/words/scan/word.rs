mod variadic;
use super::super::expansion::{take_expansion, ANSI_C};
use super::super::shell_syntax::{
    is_ansi_c_start, is_dollar_expansion_starter, is_escaped, quoted_reference_len,
    quoted_special_len, unescape_quoted,
};
use super::super::{push_char, Word};
use super::Scan;
use variadic::is_braced_variadic;

impl Scan<'_> {
    pub(super) fn quoted(&mut self, ch: char) -> bool {
        let Some(quote) = self.quoting else {
            return false;
        };
        if quote == '"' && self.expansion(ch) {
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
        if (ch == quote && !(quote == '"' && self.escaped())) || (quote == ANSI_C && ch == '\'') {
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
        if (ch != '\'' && ch != '"') || self.escaped() {
            return false;
        }
        if self.word.is_empty() && !self.word_quoted {
            self.word_line = self.line;
        }
        let ansi_c = ch == '\'' && is_ansi_c_start(self.chars, self.index);
        self.quoting = Some(if ansi_c { ANSI_C } else { ch });
        self.word_quoted = true;
        self.index += 1;
        true
    }

    pub(super) fn expansion(&mut self, ch: char) -> bool {
        if self.escaped() {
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
            if let Some(reference) = reference {
                self.word_parameter_expansions.push(reference);
            }
        }
        if self.quoting.is_none() {
            self.word_bare_expansion = self.word_bare_expansion.or(reference);
        } else {
            self.word_quoted_expansion = self.word_quoted_expansion.or(reference);
        }
        if ch == '`' {
            self.current.dynamic = true;
            if let Some((start, start_line)) = self.backtick_start.take() {
                let raw = &self.chars[start..self.index];
                // Inside `"…"`, Bash unescapes `\"` before it runs the body.
                let body = match self.quoting {
                    Some('"') => unescape_quoted(raw),
                    _ => raw.iter().collect(),
                };
                self.substitutions.push((start_line, start, body));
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
            self.substitutions.push((body_line, body_start, body));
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

    pub(super) fn flush_word(&mut self) {
        let quoted = std::mem::take(&mut self.word_quoted);
        if self.redirect_operand && (quoted || !self.word.is_empty()) {
            self.redirect_operand = false;
            self.discard_word();
            return;
        }
        let expansion_may_split = std::mem::take(&mut self.word_expansion_may_split);
        let quoted_expansion = self.word_quoted_expansion.take();
        let bare_expansion = self.word_bare_expansion.take();
        let parameter_expansions = std::mem::take(&mut self.word_parameter_expansions);
        let inner_quoting = std::mem::take(&mut self.word_quotes);
        // A pattern word is kept only for what it expands.
        let pattern = self.in_pattern();
        if pattern && !self.word.contains(['$', '`']) {
            self.word.clear();
        } else if quoted || !self.word.is_empty() {
            self.current.words.push(Word {
                text: std::mem::take(&mut self.word),
                line: self.word_line,
                expansion_may_split,
                quoted_expansion,
                bare_expansion,
                parameter_expansions,
                header: pattern,
                quotes: inner_quoting,
            });
            if !quoted && !pattern {
                self.mark_header();
                self.track_case();
            }
        }
    }
    pub(super) fn discard_word(&mut self) {
        self.word.clear();
        self.word_expansion_may_split = false;
        self.word_quoted_expansion = None;
        self.word_bare_expansion = None;
        self.word_parameter_expansions.clear();
        self.word_quotes = Default::default();
    }
}
