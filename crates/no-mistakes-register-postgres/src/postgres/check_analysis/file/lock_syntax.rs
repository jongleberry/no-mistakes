use crate::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_postgres_engine::lock_reason::LockReasonSyntax;

pub(super) fn for_plan(
    embedded: &[(EmbeddedSqlOptions, EmbeddedSqlFileFacts)],
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    plan: &CheckFactPlan,
) -> Option<LockReasonSyntax> {
    collect(embedded, source, program, plan.postgres_lock_reason)
}

pub(super) fn collect(
    embedded: &[(EmbeddedSqlOptions, EmbeddedSqlFileFacts)],
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    fragment_reasons: bool,
) -> Option<LockReasonSyntax> {
    let scanned = embedded
        .iter()
        .flat_map(|(_, file)| &file.postgres_rule_ids)
        .any(|id| {
            matches!(
                id.as_str(),
                "postgres-lock-reason"
                    | "postgres-lock-ordering"
                    | "postgres-conflict-ordering"
                    | "postgres-lock-written-rows-only"
            )
        });
    let exporter = fragment_reasons
        && embedded.iter().any(|(_, file)| {
            file.exported_constants
                .values()
                .any(|constant| constant.fragment && !constant.sql.sql.is_empty())
        });
    (scanned || exporter).then(|| LockReasonSyntax::collect(source, program))
}
