use super::CommentIndex;
use crate::codebase::postgres::check_analysis::file::LockReasonSyntax;

impl CommentIndex {
    pub(in super::super) fn for_ts(
        source: &str,
        syntax: &LockReasonSyntax,
        spans: &[(u32, u32)],
    ) -> Self {
        let mut index = Self::empty(source);
        index.line_starts = std::iter::once(0)
            .chain(source.match_indices('\n').map(|(byte, _)| byte + 1))
            .collect();
        index.semicolons = syntax
            .semicolons
            .iter()
            .map(|&byte| index.position(byte as usize))
            .collect();
        index.call_ends = syntax
            .call_ends
            .iter()
            .map(|(&start, &end)| (start, index.position(end as usize)))
            .collect();
        index.function_scope_changes.clone_from(&syntax.function_scope_changes);

        let mut before = 0;
        for &(start, end) in spans {
            let (start, end) = (start as usize, end as usize);
            index.mark_ts_code(source, before, start);
            index.push_ts_comment(source, start, end);
            before = end;
        }
        index.mark_ts_code(source, before, source.len());
        index
    }

    fn position(&self, offset: usize) -> (usize, usize) {
        let line = self.line_starts.partition_point(|&start| start <= offset);
        (line, offset - self.line_starts[line - 1] + 1)
    }

    fn mark_ts_code(&mut self, source: &str, start: usize, end: usize) {
        let mut offset = start;
        let (mut line, _) = self.position(start);
        for segment in source[start..end].split_inclusive('\n') {
            let code = segment.trim();
            if !code.is_empty() {
                let leading = segment.len() - segment.trim_start().len();
                let column = offset + leading - self.line_starts[line - 1] + 1;
                self.mark_code(line, column);
                self.mark_code(line, column + code.len() - 1);
            }
            offset += segment.len();
            line += 1;
        }
    }

    fn push_ts_comment(&mut self, source: &str, start: usize, end: usize) {
        let start_position = self.position(start);
        let end_position = self.position(end);
        let function_scope = self.function_scope_at(start as u32);
        let comment = &source[start..end];
        if let Some(body) = comment.strip_prefix("//") {
            self.push_comment(start_position, end_position, body, true, function_scope);
        } else if let Some(body) = comment
            .strip_prefix("/*")
            .and_then(|body| body.strip_suffix("*/"))
        {
            self.push_comment(start_position, end_position, body, false, function_scope);
        }
    }
}
