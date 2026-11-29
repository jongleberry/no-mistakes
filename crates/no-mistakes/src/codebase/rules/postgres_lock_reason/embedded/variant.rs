use super::EmbeddedCtx;
mod helper;
mod origins;
#[cfg(test)]
mod tests;
use crate::codebase::postgres::statements::SqlFactSite;
use crate::codebase::postgres::{EmbeddedSqlCall, SqlByteOrigins, SqlStatementFileFacts};
use no_mistakes_postgres_engine::lock_inventory::Positions;
use crate::codebase::rules::postgres_lock_reason::comment::ReasonStatus;
use crate::codebase::rules::postgres_lock_reason::comments_index::CommentIndex;
use crate::codebase::rules::postgres_lock_reason::findings::{
    is_lock_category, statement_has_lock_work, unanalyzable_finding, FileOutcome, SiteIdentity,
    PARSE_GAP, ROUTINE_GAP,
};
use crate::codebase::rules::RuleFinding;
use no_mistakes_postgres_sql::statement_facts::SqlIsolation;
use origins::merge_local_ts_reason;

struct VariantContext<'a> {
    rel: &'a str,
    call_line: usize,
    helper_application: bool,
    call_start: u32,
    marker: &'a str,
    sql_comments: &'a CommentIndex,
    variant_offsets: Option<&'a SqlByteOrigins>,
    ts_index: Option<&'a CommentIndex>,
    call_status: ReasonStatus,
    isolation: Option<SqlIsolation>,
}

pub(super) fn check_variant(
    ctx: &mut EmbeddedCtx<'_, '_>,
    call: &EmbeddedSqlCall,
    variant_index: usize,
    statement: &SqlStatementFileFacts,
    inherited: Option<SqlIsolation>,
) {
    if is_truncated_variant(call, variant_index) {
        ctx.out.unanalyzable.push(unanalyzable_finding(
            ctx.rel,
            call.line as usize,
            "executor SQL alternatives are incomplete",
        ));
        return;
    }
    let mut positions = None;
    record_variant_gaps(
        ctx.rel,
        call,
        variant_index,
        statement,
        &mut positions,
        &mut ctx.out.unanalyzable,
    );
    if statement.parse_failed || !statement_has_lock_work(ctx.options, statement) {
        return;
    }
    let sql_comments = CommentIndex::for_sql(variant_sql_text(call, variant_index))
        .with_marker(&ctx.options.marker);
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
        marker: &ctx.options.marker,
        sql_comments: &sql_comments,
        variant_offsets: call
            .variants
            .get(variant_index)
            .map(|variant| &variant.sql_source_offsets),
        ts_index,
        call_status,
        isolation: inherited,
    };
    check_embedded_locks(&check, statement, positions, ctx.out);
    helper::check_embedded_helpers(ctx.options, &check, statement, positions, ctx.out);
}

fn is_truncated_variant(call: &EmbeddedSqlCall, variant_index: usize) -> bool {
    call.variants
        .get(variant_index)
        .is_some_and(|variant| variant.variants_truncated)
}

fn record_variant_gaps<'c>(
    rel: &str,
    call: &'c EmbeddedSqlCall,
    variant_index: usize,
    statement: &SqlStatementFileFacts,
    positions: &mut Option<Positions<'c>>,
    unanalyzable: &mut Vec<RuleFinding>,
) {
    for (site, line) in statement.parse_failure_sites() {
        let report_line = if site_is_imported(statement, site) {
            call.line as usize
        } else {
            line
        };
        unanalyzable.push(unanalyzable_finding(rel, report_line, PARSE_GAP));
    }
    for &line in &statement.lock_inventory_unanalyzed {
        let (_, report_line, _) = positions
            .get_or_insert_with(|| Positions::new(call, variant_index))
            .source(line, 1);
        unanalyzable.push(unanalyzable_finding(rel, report_line, ROUTINE_GAP));
    }
}

fn check_embedded_locks(
    check: &VariantContext<'_>,
    statement: &SqlStatementFileFacts,
    positions: &Positions<'_>,
    out: &mut FileOutcome,
) {
    for lock in statement
        .lock_inventory
        .iter()
        .filter(|lock| is_lock_category(&lock.category))
    {
        let (source_file, origin_line, offset, fragment_column) =
            positions.origin(lock.line, lock.column);
        let report_line = if source_file.is_some() || check.helper_application {
            check.call_line
        } else {
            origin_line
        };
        let (stmt_source_file, stmt_source_line, _) =
            positions.source(lock.statement_start_line, lock.statement_start_column);
        let stmt_offset =
            positions.mapped_offset(lock.statement_start_line, lock.statement_start_column);
        let base = check
            .sql_comments
            .status_for_sql_statement(
                lock.statement_start_line,
                lock.statement_start_column,
                lock.statement_end_line,
            )
            .merge(check.call_status);
        let status = merge_local_ts_reason(
            base,
            !check.helper_application && stmt_source_file.is_none(),
            stmt_source_line,
            stmt_offset,
            check,
        );
        let identity_column = if source_file.is_some() {
            fragment_column
        } else {
            lock.column
        };
        let isolation = statement
            .lock_isolation
            .at(lock.line, lock.column, check.isolation);
        out.push_reason(
            check.rel,
            (
                report_line,
                SiteIdentity::mapped(
                    source_file,
                    origin_line,
                    identity_column,
                    offset.or_else(|| check.variant_offset(positions, lock.line, lock.column)),
                    check.call_start,
                ),
            ),
            &lock.category,
            status,
            check.marker,
            isolation,
        );
    }
}

fn site_is_imported(statement: &SqlStatementFileFacts, site: SqlFactSite) -> bool {
    statement
        .variant_locations
        .as_ref()
        .and_then(|locations| locations.position(site))
        .is_some_and(|position| position.source_path.is_some())
}

fn variant_sql_text(call: &EmbeddedSqlCall, variant_index: usize) -> &str {
    call.variants
        .get(variant_index)
        .filter(|_| !call.mirrors_single_variant())
        .map(|variant| variant.sql_text.as_str())
        .unwrap_or_else(|| call.sql_text.as_deref().unwrap_or_default())
}
