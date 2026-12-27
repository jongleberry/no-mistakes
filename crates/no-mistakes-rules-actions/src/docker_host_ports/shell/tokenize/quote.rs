use super::Tok;

impl Tok<'_> {
    // Actions interpolates before the shell reads quotes, spaces or operators.
    pub(super) fn expression(&mut self, rest: &str) -> bool {
        let Some(body) = rest.strip_prefix("${{") else {
            return false;
        };
        let Some(end) = crate::script_expressions::interpolated_expression_end(body) else {
            return false;
        };
        let expression = &rest[..3 + end + 2];
        self.mark_open();
        self.word.push_str(expression);
        self.line += expression.bytes().filter(|&b| b == b'\n').count();
        self.index += expression.chars().count();
        true
    }

    pub(super) fn start_quote(&mut self) -> bool {
        let ch = self.ch();
        if ch == '\'' || ch == '"' {
            self.mark_open();
            self.word_quoted = true;
            self.quote = Some(ch);
            self.index += 1;
            return true;
        }
        false
    }

    pub(super) fn quoted_single(&mut self) -> bool {
        if self.quote != Some('\'') {
            return false;
        }
        let ch = self.ch();
        if ch == '\n' {
            self.line += 1;
        }
        if ch == '\'' {
            self.quote = None;
        } else {
            self.word.push(ch);
        }
        self.index += 1;
        true
    }

    pub(super) fn quoted_double(&mut self) -> bool {
        if self.quote != Some('"') {
            return false;
        }
        if self.escaped_quote() || self.double_newline() || self.double_end() {
            return true;
        }
        self.word.push(self.ch());
        self.index += 1;
        true
    }

    fn escaped_quote(&mut self) -> bool {
        if self.ch() != '\\' || self.index + 1 >= self.chars.len() {
            return false;
        }
        let next = self.chars[self.index + 1];
        if next == '\n' {
            self.line += 1;
        } else {
            self.word.push(next);
        }
        self.index += 2;
        true
    }

    fn double_newline(&mut self) -> bool {
        if self.ch() != '\n' {
            return false;
        }
        self.line += 1;
        self.word.push('\n');
        self.index += 1;
        true
    }

    fn double_end(&mut self) -> bool {
        let ch = self.ch();
        if ch == '"' {
            self.quote = None;
            self.index += 1;
            return true;
        }
        if ch == '`' {
            self.word_dynamic = true;
            return self.capture_backtick();
        }
        if ch == '$' && self.chars.get(self.index + 1) == Some(&'(') {
            self.word_dynamic = true;
            return self.capture_dollar();
        }
        false
    }
}
