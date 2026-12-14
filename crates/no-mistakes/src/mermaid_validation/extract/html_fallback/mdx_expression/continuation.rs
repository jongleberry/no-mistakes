use super::MdxExpressionScanner;

pub(super) enum LeadingContinuation {
    Continue,
    Defer,
    End,
}

impl MdxExpressionScanner {
    pub(crate) fn is_esm_line_complete(&self) -> bool {
        self.esm_line_complete
    }

    pub(crate) fn observe_indented_code_while_masking(&mut self, source: &[u8]) {
        let mut offset = 0;
        while offset < source.len() && self.is_masking_markdown() {
            let line_end = source[offset..]
                .iter()
                .position(|byte| matches!(byte, b'\r' | b'\n'))
                .map_or(source.len(), |len| offset + len);
            let line = &source[offset..line_end];
            if self.esm_line_complete && matches!(self.literal, super::Literal::None) {
                match self.classify_deferred_indented_block(&source[offset..]) {
                    LeadingContinuation::Continue => self.esm_line_complete = false,
                    LeadingContinuation::Defer => break,
                    LeadingContinuation::End => {
                        self.close_esm();
                        break;
                    }
                }
            }
            self.observe_line_until_closed(line, true, true);
            offset = (line_end + 1).min(source.len());
        }
    }

    fn classify_deferred_indented_block(&self, source: &[u8]) -> LeadingContinuation {
        if self.last_js_code_byte == Some(b';') {
            return LeadingContinuation::End;
        }
        let Some(pos) = scan_past_ws_and_comments(source) else {
            // An unclosed `/*` in an indented code block (such as a glob example)
            // must not open a JavaScript block comment across following Markdown.
            return LeadingContinuation::End;
        };
        if pos == source.len() {
            return LeadingContinuation::Defer;
        }
        continuation_token_kind(&source[pos..])
    }

    pub(super) fn resolve_deferred_esm(&mut self, line: &[u8]) {
        if !self.esm_line_complete || !matches!(self.literal, super::Literal::None) {
            return;
        }
        if self.last_js_code_byte == Some(b';')
            && line.iter().all(|byte| matches!(byte, b' ' | b'\t'))
        {
            self.close_esm();
            return;
        }
        match leading_esm_continuation(line) {
            LeadingContinuation::Continue if self.last_js_code_byte != Some(b';') => {
                self.esm_line_complete = false;
            }
            LeadingContinuation::Defer => {}
            LeadingContinuation::Continue | LeadingContinuation::End => self.close_esm(),
        }
    }

    pub(crate) fn resolve_deferred_esm_before_markdown(&mut self, source: &str, start: usize) {
        let line_end = source.as_bytes()[start..]
            .iter()
            .position(|byte| matches!(byte, b'\r' | b'\n'))
            .map_or(source.len(), |offset| start + offset);
        self.resolve_deferred_esm(&source.as_bytes()[start..line_end]);
    }

    pub(super) fn close_esm(&mut self) {
        self.esm = false;
        self.esm_line_complete = false;
        self.last_js_code_byte = None;
        self.esm_export_prefix = false;
        self.esm_value_pending = false;
    }
}

pub(super) fn leading_esm_continuation(line: &[u8]) -> LeadingContinuation {
    let line = &line[line
        .iter()
        .take_while(|byte| matches!(byte, b' ' | b'\t'))
        .count()..];
    if line.is_empty() || line.starts_with(b"//") || line.starts_with(b"/*") {
        return LeadingContinuation::Defer;
    }
    continuation_token_kind(line)
}

fn scan_past_ws_and_comments(source: &[u8]) -> Option<usize> {
    let mut index = 0;
    while index < source.len() {
        match source[index] {
            b' ' | b'\t' | b'\r' | b'\n' => index += 1,
            b'/' if source.get(index + 1) == Some(&b'/') => {
                index += 2;
                while index < source.len() && !matches!(source[index], b'\r' | b'\n') {
                    index += 1;
                }
            }
            b'/' if source.get(index + 1) == Some(&b'*') => {
                let close = source[index + 2..].windows(2).position(|w| w == b"*/")?;
                index += 2 + close + 2;
            }
            _ => return Some(index),
        }
    }
    Some(source.len())
}

fn continuation_token_kind(rest: &[u8]) -> LeadingContinuation {
    let backticks = rest.iter().take_while(|byte| **byte == b'`').count();
    let tagged_template = (1..=2).contains(&backticks);
    let instanceof_keyword = rest.strip_prefix(b"instanceof").is_some_and(|after| {
        !after
            .first()
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$'))
    });
    if tagged_template
        || rest.starts_with(b"!=")
        || instanceof_keyword
        || b".?([+-*/%&|^<>=,".contains(&rest[0])
    {
        LeadingContinuation::Continue
    } else {
        LeadingContinuation::End
    }
}
