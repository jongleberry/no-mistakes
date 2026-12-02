use super::super::expansion::{take_expansion, ANSI_C};
use super::super::shell_syntax::{is_ansi_c_start, is_dollar_expansion_starter, is_escaped};
use super::super::{flush_word, push_char};
use super::Scan;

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
        if ch == quote || (quote == ANSI_C && ch == '\'') {
            self.quoting = None;
        } else {
            push_char(&mut self.word, &mut self.word_line, self.line, ch);
            if ch == '\n' {
                self.line += 1;
            }
        }
        self.index += 1;
        true
    }

    pub(super) fn start_quote(&mut self, ch: char) -> bool {
        if ch != '\'' && ch != '"' {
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
        if self.quoting.is_none()
            && (ch == '`'
                || (ch == '$' && is_dollar_expansion_starter(self.chars.get(self.index + 1))))
        {
            self.word_expansion_may_split = true;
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
            .map(|len| (self.word.len(), len));
        if self.quoting.is_none() {
            self.word_bare_expansion = self.word_bare_expansion.or(reference);
        } else {
            self.word_quoted_expansion = self.word_quoted_expansion.or(reference);
        }
        if ch == '`' {
            self.current.dynamic = true;
            if let Some((start, start_line)) = self.backtick_start.take() {
                let body: String = self.chars[start..self.index].iter().collect();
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
        flush_word(
            &mut self.word,
            &mut self.current,
            self.word_line,
            quoted,
            &mut self.word_expansion_may_split,
            &mut self.word_quoted_expansion,
            &mut self.word_bare_expansion,
        );
    }
    pub(super) fn discard_word(&mut self) {
        self.word.clear();
        self.word_expansion_may_split = false;
        self.word_quoted_expansion = None;
        self.word_bare_expansion = None;
    }
}

fn quoted_reference_len(after_dollar: &[char]) -> Option<usize> {
    let braced = after_dollar.first() == Some(&'{');
    let name = &after_dollar[usize::from(braced)..];
    let len = name
        .iter()
        .take_while(|character| character.is_ascii_alphanumeric() || **character == '_')
        .count();
    if len == 0 || (braced && name.get(len) != Some(&'}')) {
        return None;
    }
    Some(len + if braced { 3 } else { 1 })
}

fn is_braced_variadic(expansion: &str, prefix: &str) -> bool {
    let Some(body) = expansion
        .strip_prefix("${")
        .and_then(|body| body.strip_suffix('}'))
    else {
        return false;
    };
    let operator = if let Some(operator) = body.strip_prefix('@') {
        operator
    } else {
        let Some((name, operator)) = body.split_once("[@]") else {
            return false;
        };
        let name = name.strip_prefix('!').unwrap_or(name);
        if name.is_empty()
            || !name
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == b'_')
        {
            return false;
        }
        operator
    };
    let alternate = operator
        .strip_prefix(":+")
        .or_else(|| operator.strip_prefix('+'));
    // A literal prefix keeps the word present if the alternate is omitted.
    !alternate.is_some_and(|value| {
        !prefix.is_empty()
            && prefix
                .bytes()
                .all(|ch| ch.is_ascii_alphanumeric() || b"-_.:/".contains(&ch))
            && !value.contains(['$', '`', '\\', '"', '\''])
    })
}
