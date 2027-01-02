use super::{is_unresolved_call, variant, variant_count, EmbeddedCtx};
use crate::lock_reason::comments_index::TsComments;
use crate::lock_reason::findings::FileOutcome;
use crate::lock_reason::Policy;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, SqlStatementFileFacts};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::BTreeMap;
use std::path::Path;

/// Row-lock documentation for each recovered embedded alternative. Keys are
/// `(embedded call index, variant index)` and each value follows lock-inventory order.
pub fn documented_row_lock_coverage(
    options: &Policy<'_>,
    path: &Path,
    sources: &dyn RuleSources,
    syntax: Option<&LockReasonSyntax>,
    spans: &[(u32, u32)],
    embedded: &EmbeddedSqlFileFacts,
    statements: &[SqlStatementFileFacts],
) -> BTreeMap<(usize, usize), Vec<bool>> {
    let fragments = crate::lock_reason::FragmentReasons::default();
    let mut ts_comments = TsComments {
        path,
        fragments: &fragments,
        sources,
        syntax,
        marker: options.marker,
        spans,
        locks: Default::default(),
        index: None,
    };
    let mut prepared = Vec::new();
    {
        let mut out = FileOutcome::default();
        let mut ctx = EmbeddedCtx {
            options,
            rel: "",
            ts_comments: &mut ts_comments,
            out: &mut out,
        };
        let mut remaining = statements;
        for call in &embedded.calls {
            let count = variant_count(call).min(remaining.len());
            let (versions, rest) = remaining.split_at(count);
            remaining = rest;
            let positions = if is_unresolved_call(call) {
                (0..versions.len()).map(|_| None).collect()
            } else {
                variant::origins::prepare(&mut ctx, call, versions)
            };
            prepared.push((call, versions, positions));
        }
    }
    let ts_index = ts_comments.get();
    let mut documented = BTreeMap::new();
    for (call_index, (call, versions, positions)) in prepared.into_iter().enumerate() {
        for (variant_index, (statement, positions)) in versions.iter().zip(positions).enumerate() {
            let Some(positions) = positions else {
                continue;
            };
            let coverage = variant::row_lock_documentation(
                options.marker,
                call,
                variant_index,
                statement,
                &positions,
                syntax,
                ts_index,
            );
            if !coverage.is_empty() {
                documented.insert((call_index, variant_index), coverage);
            }
        }
    }
    documented
}
