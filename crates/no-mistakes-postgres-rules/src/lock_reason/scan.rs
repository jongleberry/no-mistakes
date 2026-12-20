use super::comments_index::CommentIndex;
use super::findings::{
    is_lock_category, matches_sql_helper, statement_has_lock_work, unanalyzable_finding,
    FileOutcome, SiteIdentity, ADVISORY_GAP, PARSE_GAP, ROUTINE_GAP,
};
use super::Policy;
use no_mistakes_postgres_engine::SqlStatementFileFacts;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::Path;

pub fn check_native(
    options: &Policy,
    path: &Path,
    rel: &str,
    sources: &dyn RuleSources,
    statements: &[SqlStatementFileFacts],
) -> anyhow::Result<FileOutcome> {
    let mut out = FileOutcome::default();
    for statement in statements {
        record_sql_gaps(options, rel, statement, &mut out);
    }
    if !statements
        .iter()
        .any(|s| s.has_native_lock_facts() && statement_has_lock_work(options, s))
    {
        return Ok(out);
    }
    let source = sources.read_source_path(path)?;
    let comments = CommentIndex::for_sql(&source).with_marker(options.marker);
    let mut routines = no_mistakes_postgres_engine::fx::FxHashMap::default();
    for statement in statements
        .iter()
        .filter(|s| s.has_native_lock_facts() && statement_has_lock_work(options, s))
    {
        for lock in statement
            .lock_inventory
            .iter()
            .filter(|lock| is_lock_category(&lock.category))
        {
            let status = if let Some((body, line, column, end)) = &lock.routine_statement {
                routines
                    .entry(body.as_ptr())
                    .or_insert_with(|| CommentIndex::for_sql(body).with_marker(options.marker))
                    .status_for_sql_statement(*line, *column, *end)
            } else {
                comments.status_for_sql_statement(
                    lock.statement_start_line,
                    lock.statement_start_column,
                    lock.statement_end_line,
                )
            };
            let isolation = lock.isolation_at(&statement.lock_isolation, None);
            out.push_reason(
                rel,
                (lock.line, SiteIdentity::local(lock.line, lock.column)),
                &lock.category,
                status,
                options.marker,
                isolation,
            );
        }
        for call in statement
            .function_calls
            .iter()
            .filter(|call| matches_sql_helper(options, call))
        {
            let status = comments.status_for_sql_line(call.line, call.column);
            let isolation =
                call.isolation_at(&statement.lock_isolation, call.line, call.column, None);
            out.push_reason(
                rel,
                (call.line, SiteIdentity::local(call.line, call.column)),
                "helper",
                status,
                options.marker,
                isolation,
            );
        }
    }
    Ok(out)
}

fn record_sql_gaps(
    options: &Policy,
    rel: &str,
    statement: &SqlStatementFileFacts,
    out: &mut FileOutcome,
) {
    for (_, line) in statement.lock_parse_failure_sites() {
        out.unanalyzable
            .push(unanalyzable_finding(rel, line, PARSE_GAP));
    }
    for (line, _) in statement.native_lock_gaps(|call| matches_sql_helper(options, call)) {
        out.rule_local_gaps
            .push(unanalyzable_finding(rel, line, ROUTINE_GAP));
    }
    for (line, _) in super::gaps::unmatched_advisories(options, statement) {
        out.rule_local_gaps
            .push(unanalyzable_finding(rel, line, ADVISORY_GAP));
    }
}
