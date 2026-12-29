use crate::{postgres_lock_inventory, postgres_lock_reason};
use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::PostgresFilesystemRequest;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub(crate) fn run_diagnostics(
    request: PostgresFilesystemRequest<'_>,
) -> Option<Result<AnalysisDiagnostics>> {
    if request.rule_id == postgres_lock_reason::RULE_ID {
        return Some(
            postgres_lock_reason::diagnostics_with_files_sources_and_facts(
                request.root,
                request.config,
                request.files,
                request.sources,
                request.facts,
                request.defer_suppression,
            ),
        );
    }
    no_mistakes_core::codebase::rules::postgres_hooks::run_diagnostics(request)
}

pub(crate) fn require_standalone_lock_inventory(config: &NoMistakesConfig) -> Result<()> {
    postgres_lock_inventory::standalone_application(config).map(drop)
}
