use crate::{
    empty_replay, postgres_explain_write_rollback, postgres_lock_inventory, postgres_lock_reason,
    postgres_no_test_state_mutation,
};
use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::{
    PostgresEmptyReplayRequest, PostgresFilesystemRequest, PostgresPathMatcher,
};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(crate) fn run_diagnostics(
    request: PostgresFilesystemRequest<'_>,
) -> Option<Result<AnalysisDiagnostics>> {
    if request.rule_id == postgres_explain_write_rollback::RULE_ID {
        return Some(
            postgres_explain_write_rollback::diagnostics_with_files_sources_and_facts(
                request.root,
                request.config,
                request.files,
                request.sources,
                request.facts,
                request.defer_suppression,
            ),
        );
    }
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
    None
}

pub(crate) fn require_standalone_lock_inventory(config: &NoMistakesConfig) -> Result<()> {
    postgres_lock_inventory::standalone_application(config).map(drop)
}

pub(crate) fn test_state_mutation_matcher(
    rule: &RuleDef,
    allow_rust: bool,
) -> Result<PostgresPathMatcher> {
    let compiled =
        postgres_no_test_state_mutation::CompiledOptions::new(&rule.try_rule_options()?)?;
    Ok(Box::new(move |path, relative| {
        compiled.includes_relative(path, relative, allow_rust)
    }))
}

pub(crate) fn empty_replay_finding(
    request: &PostgresEmptyReplayRequest<'_>,
    migrations: &[String],
) -> Result<Option<RuleFinding>> {
    empty_replay::application_finding(
        &empty_replay::Application {
            root: request.root,
            config: request.config,
            rule: request.rule,
            files: request.files,
            sources: request.sources,
            facts: request.facts,
            catalog: request.catalog,
        },
        migrations,
    )
}
