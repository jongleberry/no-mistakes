use super::{origins, variant_sql_text, VariantContext};
use crate::lock_reason::{comment::ReasonStatus, comments_index::CommentIndex};
use no_mistakes_postgres_engine::lock_inventory::Positions;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, SqlStatementFileFacts};

fn row_lock_category(category: &str) -> bool {
    matches!(
        category,
        "for-update" | "for-no-key-update" | "for-share" | "for-key-share"
    )
}

/// Whether each visible row lock in one recovered alternative carries a
/// complete reason, in lock-inventory order.
pub(crate) fn row_lock_documentation(
    marker: &str,
    call: &EmbeddedSqlCall,
    variant_index: usize,
    statement: &SqlStatementFileFacts,
    positions: &Positions<'_>,
    syntax: Option<&LockReasonSyntax>,
    ts_index: Option<&CommentIndex>,
) -> Vec<bool> {
    let sql_comments =
        CommentIndex::for_sql(variant_sql_text(call, variant_index)).with_marker(marker);
    let call_status = ts_index.map_or(ReasonStatus::Absent, |comments| {
        let mut status = comments.status_for_ts_offset(call.line as usize, call.execution_range.0);
        if let (Some(helper), Some(offset)) = (&call.lock_helper, call.local_lock_helper_offset) {
            status = status.merge(comments.status_for_ts_offset(helper.1 as usize, offset));
        }
        status
    });
    let check = VariantContext {
        rel: "",
        call_line: call.line as usize,
        helper_application: call.lock_helper.is_some(),
        call_start: call.execution_range.0,
        marker,
        sql_comments: &sql_comments,
        variant: call.variants.get(variant_index),
        syntax,
        ts_index,
        call_status,
        isolation: None,
    };
    let mut documented = Vec::new();
    for lock in statement
        .lock_inventory
        .iter()
        .filter(|lock| row_lock_category(&lock.category))
    {
        let base = check
            .sql_comments
            .status_for_sql_statement(
                lock.statement_start_line,
                lock.statement_start_column,
                lock.statement_end_line,
            )
            .merge(check.call_status);
        let sites = [
            (lock.statement_start_line, lock.statement_start_column),
            (lock.line, lock.column),
        ];
        let status = origins::merge_site_reasons(base, positions, sites, &check);
        documented.push(matches!(status, ReasonStatus::Valid | ReasonStatus::Ux));
    }
    documented
}
