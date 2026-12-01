mod transaction;
mod variant;

use super::findings::{push_undeclared_executors, unanalyzable_finding, FileOutcome, TsComments};
use super::options::CompiledOptions;
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{EmbeddedSqlCall, EmbeddedSqlKind};
use anyhow::Result;
use std::path::Path;

pub(super) struct EmbeddedCtx<'a, 'source> {
    pub(super) options: &'a CompiledOptions,
    pub(super) rel: &'a str,
    pub(super) ts_comments: &'a mut TsComments<'source>,
    pub(super) out: &'a mut FileOutcome,
}

pub(super) fn collect(
    options: &CompiledOptions,
    path: &Path,
    rel: &str,
    facts: &dyn SqlFactContext,
    ts_comments: &mut TsComments<'_>,
    out: &mut FileOutcome,
) -> Result<()> {
    let embedded = facts.embedded_sql(path, &options.embedded)?;
    let mut statements = facts.postgres_statements(path, Some(&options.embedded))?;
    push_undeclared_executors(
        rel,
        &embedded.undeclared_executor_types,
        &mut out.unanalyzable,
    );
    let mut ctx = EmbeddedCtx {
        options,
        rel,
        ts_comments,
        out,
    };
    let mut transactions = transaction::Isolation::default();
    let mut prepared_calls = Vec::with_capacity(embedded.calls.len());
    for call in &embedded.calls {
        let (versions, remaining) = statements.split_at(variant_count(call));
        statements = remaining;
        let unresolved = is_unresolved_call(call, versions.is_empty());
        let effect = transactions.effect(call, versions, unresolved);
        prepared_calls.push((call, versions, unresolved, effect));
    }
    // An executor runs after calls evaluated inside its arguments.
    prepared_calls.sort_by_key(|(call, ..)| call.execution_range.1);
    for (call, versions, unresolved, effect) in prepared_calls {
        let inherited = transactions.record(call, effect);
        if unresolved {
            ctx.out.unanalyzable.push(unanalyzable_finding(
                ctx.rel,
                call.line as usize,
                "executor SQL could not be resolved",
            ));
            continue;
        }
        for (variant_index, statement) in versions.iter().enumerate() {
            variant::check_variant(&mut ctx, call, variant_index, statement, inherited);
        }
    }
    debug_assert!(statements.is_empty());
    Ok(())
}

fn variant_count(call: &EmbeddedSqlCall) -> usize {
    if call.variants.is_empty() {
        usize::from(call.sql_text.is_some())
    } else {
        call.variants.len()
    }
}

fn is_unresolved_call(call: &EmbeddedSqlCall, versions_empty: bool) -> bool {
    call.variants.is_empty() && (versions_empty || call.kind == EmbeddedSqlKind::Dynamic)
}
