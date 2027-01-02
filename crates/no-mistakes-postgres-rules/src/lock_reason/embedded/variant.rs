use super::EmbeddedCtx;
mod documented;
mod helper;
mod locks;
pub(super) mod origins;
pub(crate) use documented::row_lock_documentation;
#[cfg(test)]
mod tests;
use crate::lock_reason::{
    comment::ReasonStatus,
    comments_index::CommentIndex,
    findings::{
        unanalyzable_finding, FileOutcome, SiteIdentity, ADVISORY_GAP, PARSE_GAP, ROUTINE_GAP,
    },
    gaps::unmatched_advisories,
    Policy,
};
use no_mistakes_postgres_engine::lock_inventory::Positions;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_postgres_engine::{
    EmbeddedSqlCall, EmbeddedSqlVariant, SqlResidualReason, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;

struct VariantContext<'a> {
    rel: &'a str,
    call_line: usize,
    helper_application: bool,
    call_start: u32,
    marker: &'a str,
    sql_comments: &'a CommentIndex,
    variant: Option<&'a EmbeddedSqlVariant>,
    syntax: Option<&'a LockReasonSyntax>,
    ts_index: Option<&'a CommentIndex>,
    call_status: ReasonStatus,
    isolation: Option<SqlIsolation>,
}

pub(super) fn check_variant<'c>(
    ctx: &mut EmbeddedCtx<'_, '_>,
    call: &'c EmbeddedSqlCall,
    variant_index: usize,
    statement: &SqlStatementFileFacts,
    inherited: Option<SqlIsolation>,
    mut positions: Option<Positions<'c>>,
) {
    if call
        .variants
        .get(variant_index)
        .is_some_and(|v| v.variants_truncated)
    {
        ctx.out.query_gap(
            call.execution_range,
            SqlResidualReason::SqlVariantsTruncated,
            unanalyzable_finding(
                ctx.rel,
                call.line as usize,
                "executor SQL alternatives are incomplete",
            ),
        );
        return;
    }
    let has_lock_work = positions.is_some();
    record_variant_gaps(
        ctx.options,
        ctx.rel,
        call,
        variant_index,
        statement,
        &mut positions,
        ctx.out,
    );
    if !has_lock_work {
        return;
    }
    let sql_comments = CommentIndex::for_sql(variant_sql_text(call, variant_index))
        .with_marker(ctx.options.marker);
    let syntax = ctx.ts_comments.syntax;
    let fragments = ctx.ts_comments.fragments;
    let ts_index = ctx.ts_comments.get();
    let call_status = ts_index.map_or(ReasonStatus::Absent, |comments| {
        let mut status = comments.status_for_ts_offset(call.line as usize, call.execution_range.0);
        if let (Some(helper), Some(offset)) = (&call.lock_helper, call.local_lock_helper_offset) {
            status = status.merge(comments.status_for_ts_offset(helper.1 as usize, offset));
        }
        status
    });
    let positions = positions.get_or_insert_with(|| Positions::new(call, variant_index));
    let check = VariantContext {
        rel: ctx.rel,
        call_line: call.line as usize,
        helper_application: call.lock_helper.is_some(),
        call_start: call.execution_range.0,
        marker: ctx.options.marker,
        sql_comments: &sql_comments,
        variant: call.variants.get(variant_index),
        syntax,
        ts_index,
        call_status,
        isolation: inherited,
    };
    let reading = ctx.out.unmarked.len();
    locks::check_embedded_locks(&check, statement, positions, fragments, ctx.out);
    helper::check_embedded_helpers(ctx.options, &check, statement, positions, ctx.out);
    SiteIdentity::mark_neighbours(&mut ctx.out.unmarked[reading..]);
}

fn record_variant_gaps<'c>(
    options: &Policy,
    rel: &str,
    call: &'c EmbeddedSqlCall,
    variant_index: usize,
    statement: &SqlStatementFileFacts,
    positions: &mut Option<Positions<'c>>,
    out: &mut FileOutcome,
) {
    for (site, line) in statement.parse_failure_sites() {
        let imported = statement
            .variant_locations
            .as_ref()
            .and_then(|locations| locations.position(site))
            .is_some_and(|pos| pos.source_path.is_some());
        let report_line = if imported { call.line as usize } else { line };
        out.query_gap(
            call.execution_range,
            SqlResidualReason::InvalidSql,
            unanalyzable_finding(rel, report_line, PARSE_GAP),
        );
    }
    let unmatched = unmatched_advisories(options, statement).map(|pos| (pos, ADVISORY_GAP));
    for (pos, message) in statement
        .lock_inventory_unanalyzed
        .iter()
        .map(|&pos| (pos, ROUTINE_GAP))
        .chain(unmatched)
    {
        let (_, report_line, _) = positions
            .get_or_insert_with(|| Positions::new(call, variant_index))
            .source(pos.0, pos.1);
        out.rule_local_gaps
            .push(unanalyzable_finding(rel, report_line, message));
    }
}

fn variant_sql_text(call: &EmbeddedSqlCall, variant_index: usize) -> &str {
    call.variants
        .get(variant_index)
        .filter(|_| !call.mirrors_single_variant())
        .map(|variant| variant.sql_text.as_str())
        .unwrap_or_else(|| call.sql_text.as_deref().unwrap_or_default())
}
