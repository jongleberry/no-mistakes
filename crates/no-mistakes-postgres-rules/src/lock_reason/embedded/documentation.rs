use super::{is_unresolved_call, variant, variant_count, EmbeddedCtx};
use crate::lock_reason::comments_index::TsComments;
use crate::lock_reason::findings::FileOutcome;
use crate::lock_reason::Policy;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, SqlStatementFileFacts};
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::collections::BTreeSet;
use std::path::Path;

/// Recovered embedded alternatives whose visible row locks all carry complete
/// `lock-reason` documentation. Keys are `(executor start offset, variant index)`.
pub fn documented_row_lock_variants(
    options: &Policy<'_>,
    path: &Path,
    sources: &dyn RuleSources,
    syntax: Option<&LockReasonSyntax>,
    spans: &[(u32, u32)],
    embedded: &EmbeddedSqlFileFacts,
    statements: &[SqlStatementFileFacts],
) -> BTreeSet<(u32, usize)> {
    let mut ts_comments = TsComments {
        path,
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
    let mut documented = BTreeSet::new();
    for (call, versions, positions) in prepared {
        for (variant_index, (statement, positions)) in versions.iter().zip(positions).enumerate() {
            let Some(positions) = positions else {
                continue;
            };
            if variant::row_locks_documented(
                options.marker,
                call,
                variant_index,
                statement,
                &positions,
                syntax,
                ts_index,
            ) {
                documented.insert((call.execution_range.0, variant_index));
            }
        }
    }
    documented
}
