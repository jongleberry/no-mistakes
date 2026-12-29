use super::postgres;
use super::{
    postgres_explain_write_rollback, postgres_lock_reason, Result, RuleFinding,
    POSTGRES_EXPLAIN_WRITE_ROLLBACK, POSTGRES_LOCK_REASON,
};
use crate::codebase::rules::rule_set::PostgresFilesystemRequest;

pub(in crate::codebase::rules) fn run_postgres(
    request: PostgresFilesystemRequest<'_>,
) -> Option<Result<Vec<RuleFinding>>> {
    let PostgresFilesystemRequest {
        rule_id,
        root,
        config,
        files,
        sources,
        facts,
        import_scope,
        defer_suppression,
    } = request;
    if rule_id == POSTGRES_EXPLAIN_WRITE_ROLLBACK {
        return Some(
            postgres_explain_write_rollback::diagnostics_with_files_sources_and_facts(
                root, config, files, sources, facts, false,
            )
            .map(|diagnostics| diagnostics.findings),
        );
    }
    if rule_id == POSTGRES_LOCK_REASON {
        return Some(
            postgres_lock_reason::diagnostics_with_files_sources_and_facts(
                root,
                config,
                files,
                sources,
                facts,
                defer_suppression,
            )
            .map(|diagnostics| diagnostics.findings),
        );
    }
    postgres::run(rule_id, root, config, files, sources, facts, import_scope)
}
