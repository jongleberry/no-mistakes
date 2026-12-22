use super::{CommentIndex, CommentSpan, LockReasonSyntax, LockSites};
use no_mistakes_postgres_engine::EmbeddedSqlFileFacts;

/// One entry per executor, shared by findings and branch verdicts. SQL
/// comments are checked separately on each recovered alternative.
pub fn source_waivers(
    source: &str,
    file: &EmbeddedSqlFileFacts,
    syntax: Option<&LockReasonSyntax>,
    directive: &str,
) -> Option<Vec<bool>> {
    if file.call_spans.len() != file.calls.len() {
        return None;
    }
    if file.calls.is_empty() || directive.is_empty() || file.source_comment_spans.is_empty() {
        return Some(vec![false; file.calls.len()]);
    }
    let rust = file.rust.as_ref().map(|facts| LockReasonSyntax {
        function_scope_changes: facts.function_scope_changes.clone(),
        statements: facts.statements.clone(),
        block_opens: facts.block_opens.clone(),
        siblings: facts.siblings.clone(),
        semicolons: facts.semicolons.clone(),
        ..Default::default()
    });
    let sites = LockSites {
        calls: file.call_spans.iter().map(|span| span.0).collect(),
        origins: Vec::new(),
    };
    let syntax = rust.as_ref().or(syntax)?;
    let index = CommentIndex::for_ts(source, syntax, &file.source_comment_spans, &sites);
    let mut ends: Vec<_> = file.call_spans.iter().map(|span| span.1).collect();
    ends.sort_unstable();
    Some(
        file.call_spans
            .iter()
            .map(|&(offset, end)| index.waived(source, offset, end, directive, &ends))
            .collect(),
    )
}

impl CommentIndex {
    fn waived(&self, source: &str, offset: u32, end: u32, directive: &str, ends: &[u32]) -> bool {
        let scope = self.function_scope_at(offset);
        let start = self.position(offset as usize);
        let (inline, above) = self.ts_comments(start, offset);
        let last_end = ends[..ends.partition_point(|&pos| pos <= offset)]
            .last()
            .copied();
        let next = self
            .lock_offsets
            .get(self.lock_offsets.partition_point(|&pos| pos <= offset))
            .copied();
        let owns = |c: &CommentSpan| {
            if c.function_scope != scope {
                return false;
            }
            let byte = (self.line_starts[c.start_line - 1] + c.start_col - 1) as u32;
            // An above-statement waiver belongs only to the first executor.
            // A trailing waiver belongs only to the last one.
            if last_end.is_some_and(|pos| byte < pos)
                || next.is_some_and(|pos| {
                    pos < byte || byte >= end && self.position(pos as usize).0 == c.start_line
                })
            {
                return false;
            }
            let stop = self.line_starts[c.end_line - 1] + c.end_col - 1;
            crate::lock_ordering::directive::comment_contains_directive(
                &source[byte as usize..stop],
                directive,
            )
        };
        inline.into_iter().any(owns)
            || above.into_iter().flatten().any(|line| {
                self.contiguous_above(line, |c| c.function_scope == scope)
                    .into_iter()
                    .any(owns)
            })
    }
}
