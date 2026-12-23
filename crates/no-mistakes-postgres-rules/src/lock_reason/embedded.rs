mod transaction;
mod variant;

use super::comments_index::TsComments;
use super::findings::{push_undeclared_executors, unanalyzable_finding, FileOutcome};
use super::Policy;
use no_mistakes_postgres_engine::fx::FxHashSet;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, SqlStatementFileFacts};

pub(super) struct EmbeddedCtx<'a, 'source> {
    pub(super) options: &'a Policy<'a>,
    pub(super) rel: &'a str,
    pub(super) ts_comments: &'a mut TsComments<'source>,
    pub(super) out: &'a mut FileOutcome,
}

/// What was read from one TypeScript file.
pub struct FileFacts<'a> {
    pub embedded: &'a EmbeddedSqlFileFacts,
    pub statements: &'a [SqlStatementFileFacts],
    /// Spans of the calls whose helper is judged where its SQL is written.
    pub followed: Option<&'a FxHashSet<(u32, u32)>>,
}

pub fn collect(
    options: &Policy,
    rel: &str,
    facts: FileFacts<'_>,
    ts_comments: &mut TsComments<'_>,
    out: &mut FileOutcome,
    mut record_gap: impl FnMut((u32, u32), &EmbeddedSqlCall),
) {
    let FileFacts {
        embedded,
        mut statements,
        followed,
    } = facts;
    push_undeclared_executors(
        rel,
        &embedded.undeclared_executor_types,
        &mut out.rule_local_gaps,
    );
    let mut ctx = EmbeddedCtx {
        options,
        rel,
        ts_comments,
        out,
    };
    let mut transactions = transaction::Isolation::default();
    let mut prepared_calls = Vec::with_capacity(embedded.calls.len());
    for (call, &span) in embedded.calls.iter().zip(&embedded.call_spans) {
        let (versions, remaining) = statements.split_at(variant_count(call));
        statements = remaining;
        let unresolved = is_unresolved_call(call);
        // Register every configured site before the first comment lookup.
        let positions = if unresolved {
            Vec::new()
        } else {
            variant::origins::prepare(&mut ctx, call, versions)
        };
        let effect = transactions.effect(call, versions, unresolved);
        prepared_calls.push((call, versions, unresolved, effect, span, positions));
    }
    // An executor runs after calls evaluated inside its arguments.
    prepared_calls.sort_by_key(|(call, ..)| call.execution_range.1);
    for (call, versions, unresolved, effect, span, positions) in prepared_calls {
        let prior_gaps = ctx.out.unanalyzable.len();
        let inherited = transactions.record(call, effect);
        if unresolved {
            if !followed.is_some_and(|spans| spans.contains(&call.execution_range)) {
                ctx.out.unanalyzable.push(unanalyzable_finding(
                    ctx.rel,
                    call.line as usize,
                    "executor SQL could not be resolved",
                ));
            }
        } else {
            for (variant_index, (statement, positions)) in
                versions.iter().zip(positions).enumerate()
            {
                variant::check_variant(
                    &mut ctx,
                    call,
                    variant_index,
                    statement,
                    inherited,
                    positions,
                );
            }
        }
        if ctx.out.unanalyzable.len() > prior_gaps {
            record_gap(span, call);
        }
    }
    debug_assert!(statements.is_empty());
}

fn variant_count(call: &EmbeddedSqlCall) -> usize {
    if call.variants.is_empty() {
        usize::from(call.sql_text.is_some())
    } else {
        call.variants.len()
    }
}

/// Whether the rule has no SQL to read for this call.
pub fn is_unresolved_call(call: &EmbeddedSqlCall) -> bool {
    call.variants.is_empty() && (call.sql_text.is_none() || call.kind == EmbeddedSqlKind::Dynamic)
}
