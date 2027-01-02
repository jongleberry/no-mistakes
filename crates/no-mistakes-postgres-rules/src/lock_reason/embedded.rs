mod documentation;
mod transaction;
mod variant;

pub use documentation::documented_row_lock_coverage;

use super::comments_index::TsComments;
use super::findings::{push_undeclared_executors, unanalyzable_finding, FileOutcome};
use super::Policy;
use no_mistakes_postgres_engine::fx::FxHashSet;
use no_mistakes_postgres_engine::SqlResidualReason;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_postgres_engine::{EmbeddedSqlFileFacts, SqlStatementFileFacts};

pub(super) struct EmbeddedCtx<'a, 'source> {
    pub(super) options: &'a Policy<'a>,
    pub(super) rel: &'a str,
    pub(super) ts_comments: &'a mut TsComments<'source>,
    pub(super) out: &'a mut FileOutcome,
}

/// The calls of one file that hand an executor to a helper.
pub struct HandOffs<'a> {
    /// Spans of calls with no SQL of their own that get no advisory of their
    /// own. The app rule decides this from where the helper's SQL is judged.
    pub silent: &'a FxHashSet<(u32, u32)>,
    /// Calls that keep an advisory and are not among the file's executor calls.
    pub unlisted: Vec<EmbeddedSqlCall>,
}

/// What was read from one TypeScript file.
pub struct FileFacts<'a> {
    pub embedded: &'a EmbeddedSqlFileFacts,
    pub statements: &'a [SqlStatementFileFacts],
    pub followed: Option<HandOffs<'a>>,
}

pub(super) struct CallList<'a> {
    pub(super) calls: &'a [EmbeddedSqlCall],
    pub(super) call_spans: &'a [(u32, u32)],
    pub(super) statements: &'a [SqlStatementFileFacts],
    pub(super) followed: Option<HandOffs<'a>>,
    pub(super) only_span: Option<(u32, u32)>,
}

pub fn collect(
    options: &Policy,
    rel: &str,
    facts: FileFacts<'_>,
    ts_comments: &mut TsComments<'_>,
    out: &mut FileOutcome,
    record_gap: impl FnMut((u32, u32), &EmbeddedSqlCall),
) {
    let FileFacts {
        embedded,
        statements,
        followed,
    } = facts;
    push_undeclared_executors(
        rel,
        &embedded.undeclared_executor_types,
        &mut out.rule_local_gaps,
    );
    let list = CallList {
        calls: &embedded.calls,
        call_spans: &embedded.call_spans,
        statements,
        followed,
        only_span: None,
    };
    check_call_list(options, rel, list, ts_comments, out, record_gap);
}

pub(super) fn check_call_list(
    options: &Policy,
    rel: &str,
    list: CallList<'_>,
    ts_comments: &mut TsComments<'_>,
    out: &mut FileOutcome,
    mut record_gap: impl FnMut((u32, u32), &EmbeddedSqlCall),
) {
    let CallList {
        calls,
        call_spans,
        mut statements,
        followed,
        only_span,
    } = list;
    let mut ctx = EmbeddedCtx {
        options,
        rel,
        ts_comments,
        out,
    };
    let mut transactions = transaction::Isolation::default();
    let mut prepared_calls = Vec::with_capacity(calls.len());
    for (call, &span) in calls.iter().zip(call_spans) {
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
        if only_span.is_some_and(|target| span != target) {
            continue;
        }
        if unresolved {
            let silent = followed.as_ref().map(|hand_offs| hand_offs.silent);
            if !silent.is_some_and(|spans| spans.contains(&call.execution_range)) {
                push_unresolved(ctx.out, ctx.rel, call, span);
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
    for call in followed.iter().flat_map(|hand_offs| &hand_offs.unlisted) {
        push_unresolved(ctx.out, ctx.rel, call, call.execution_range);
        record_gap(call.execution_range, call);
    }
}

fn push_unresolved(out: &mut FileOutcome, rel: &str, call: &EmbeddedSqlCall, span: (u32, u32)) {
    out.query_gap_with_input(
        span,
        SqlResidualReason::OpaqueSqlTail,
        unanalyzable_finding(
            rel,
            call.line as usize,
            "executor SQL could not be resolved",
        ),
        call.input_advice(),
    );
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
