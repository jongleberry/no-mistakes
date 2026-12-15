use super::MdxExpressionScanner;

#[path = "continuation/classify.rs"]
mod classify;
use classify::classify_continuation_source;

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
        // An unclosed `/*` in an indented code block (such as a glob example)
        // must not open a JavaScript block comment across following Markdown.
        classify_continuation_source(source, LeadingContinuation::End)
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

    pub(super) fn finish_esm_line(&mut self, defer_esm_close: bool) {
        if self.esm
            && self.depth == 0
            && self.paren_depth == 0
            && self.bracket_depth == 0
            && self.jsx_expression_root_depth.is_none()
            && matches!(self.literal, super::Literal::None)
            && !esm_token_continues(self.last_js_code_byte)
            && !self.esm_export_prefix
            && !self.esm_value_pending
        {
            if defer_esm_close {
                self.esm_line_complete = true;
            } else {
                self.close_esm();
            }
        }
    }

    pub(super) fn close_esm(&mut self) {
        self.esm = false;
        self.esm_line_complete = false;
        self.last_js_code_byte = None;
        self.esm_export_prefix = false;
        self.esm_value_pending = false;
    }
}

fn esm_token_continues(byte: Option<u8>) -> bool {
    byte.is_some_and(|byte| b"=,.:?!+-*/%&|^<>".contains(&byte))
}

pub(super) fn leading_esm_continuation(line: &[u8]) -> LeadingContinuation {
    classify_continuation_source(line, LeadingContinuation::Defer)
}
