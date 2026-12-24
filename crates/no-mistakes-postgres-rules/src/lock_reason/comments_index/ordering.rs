use super::{CommentIndex, CommentSpan, LockReasonSyntax, LockSites};
use crate::lock_ordering::directive::comment_contains_directive;
use no_mistakes_postgres_engine::EmbeddedSqlFileFacts;

mod builders;
mod sites;
pub use builders::SourceWaiver;

/// One entry per executor, shared by findings and branch verdicts. SQL
/// comments are checked separately on each recovered alternative.
pub fn source_waivers(
    source: &str,
    file: &EmbeddedSqlFileFacts,
    syntax: Option<&LockReasonSyntax>,
    directive: &str,
) -> Option<Vec<SourceWaiver>> {
    if file.calls.is_empty()
        || directive.is_empty()
        || !file.source_comment_spans.iter().any(|&(start, end)| {
            comment_contains_directive(&source[start as usize..end as usize], directive)
        })
    {
        return Some(vec![SourceWaiver::default(); file.calls.len()]);
    }
    if file.call_spans.len() != file.calls.len() {
        return None;
    }
    let rust = file.rust.as_ref().map(|facts| LockReasonSyntax {
        function_scope_changes: facts.function_scope_changes.clone(),
        statements: facts.statements.clone(),
        ordering_statements: facts.ordering_statements.clone(),
        siblings: facts.siblings.clone(),
        semicolons: facts.semicolons.clone(),
        ..Default::default()
    });
    let is_rust = rust.is_some();
    let lock_sites = LockSites {
        calls: sites::site_offsets(file, is_rust),
        origins: Vec::new(),
    };
    let syntax = rust.as_ref().or(syntax)?;
    let mut index = CommentIndex::for_ts(source, syntax, &file.source_comment_spans, &lock_sites);
    // Lock reasons retain their call/declaration windows. Only ordering uses
    // control-body-aware statement spans for both leading and trailing markers.
    index
        .ordering_statements
        .clone_from(&syntax.ordering_statements);
    index.block_opens.clear();
    index.call_ends.clear();
    index.declarations.clear();
    let mut calls = sites::site_spans(&index, file, is_rust);
    calls.sort_unstable();
    calls.dedup();
    // Rust reads the construction statement as part of the call.
    let written = if is_rust {
        vec![Vec::new(); file.calls.len()]
    } else {
        builders::written_parts(&index, syntax, file)
    };
    let mut writers = calls.clone();
    writers.extend(written.iter().flatten().flatten().flatten());
    writers.sort_unstable();
    writers.dedup();
    // One bare statement in the text leaves that text without a full reason.
    let covered = |parts: &Vec<(u32, u32)>| {
        parts.iter().all(|&part| {
            let scopes = index.written_scopes(part.0);
            index.waived_in(source, part, directive, &writers, &scopes)
        })
    };
    let waivers = file.calls.iter().zip(&file.call_spans).zip(&written);
    Some(
        waivers
            .map(|((call, &span), versions)| SourceWaiver {
                call: sites::call_waived(&index, source, call, span, is_rust, directive, &calls),
                versions: versions
                    .iter()
                    .map(|parts| parts.as_ref().is_some_and(covered))
                    .collect(),
            })
            .collect(),
    )
}

impl CommentIndex {
    fn waived(
        &self,
        source: &str,
        call: (u32, u32),
        directive: &str,
        calls: &[(u32, u32)],
    ) -> bool {
        let scopes = [self.function_scope_at(call.0)];
        self.waived_in(source, call, directive, calls, &scopes)
    }

    /// `scopes` are the function scopes whose comments can cover `call`.
    fn waived_in(
        &self,
        source: &str,
        call: (u32, u32),
        directive: &str,
        calls: &[(u32, u32)],
        scopes: &[Option<u32>],
    ) -> bool {
        let (offset, _) = call;
        let statement = self.statement_at(offset);
        let scoped_calls: Vec<(u32, u32)> = statement
            .map_or(calls, |(start, end, _)| {
                let first = calls.partition_point(|&(pos, _)| pos < start);
                let last = calls.partition_point(|&(pos, _)| pos < end);
                &calls[first..last]
            })
            .iter()
            .copied()
            .filter(|&(other, _)| !self.in_foreign_body(offset, other))
            .collect();
        let start = self.position(offset as usize);
        let (inline, above) = self.ts_comments(start, offset);
        let owns = |c: &CommentSpan| {
            if !scopes.contains(&c.function_scope) {
                return false;
            }
            let byte = (self.line_starts[c.start_line - 1] + c.start_col - 1) as u32;
            if self.in_foreign_body(offset, byte) {
                return false;
            }
            let stop = self.line_starts[c.end_line - 1] + c.end_col - 1;
            let sibling_end = self
                .siblings
                .iter()
                .filter(|s| s.start <= call.0 && byte < s.end)
                .map(|s| s.end)
                .min();
            comment_contains_directive(&source[byte as usize..stop], directive)
                && owns_marker(call, byte, &scoped_calls, sibling_end)
        };
        if inline.into_iter().any(owns)
            || above.into_iter().flatten().any(|line| {
                self.contiguous_above(line, |c| scopes.contains(&c.function_scope))
                    .into_iter()
                    .any(owns)
            })
        {
            return true;
        }
        // A leading block on the declaration line can be several lines
        // before the executor. Only whitespace may separate it from the statement.
        let Some((stmt, _, _)) = statement else {
            return false;
        };
        let (line, col) = self.position(stmt as usize);
        let before = self
            .comments
            .partition_point(|c| (c.end_line, c.end_col) <= (line, col));
        self.comments[..before].last().is_some_and(|c| {
            c.end_line == line
                && source[self.line_starts[line - 1] + c.end_col - 1..stmt as usize]
                    .trim()
                    .is_empty()
                && owns(c)
        })
    }
}

/// A marker inside an executor belongs to the innermost containing call.
/// Outside the calls, leading markers use start order and trailing markers
/// use end order, which differ when an argument is itself an executor.
fn owns_marker(
    (start, end): (u32, u32),
    byte: u32,
    calls: &[(u32, u32)],
    sibling_end: Option<u32>,
) -> bool {
    if byte < start {
        return !calls
            .iter()
            .any(|&(other, stop)| other < start && byte < stop);
    }
    if byte >= end {
        let limit = sibling_end.unwrap_or(u32::MAX);
        return !calls
            .iter()
            .any(|&(other, stop)| other < limit && stop > end);
    }
    !calls
        .iter()
        .any(|&(other, stop)| start < other && other <= byte && byte < stop && stop <= end)
}
