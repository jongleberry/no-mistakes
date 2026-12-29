use crate::{
    empty_replay, postgres_bounded_statements, postgres_explicit_columns, postgres_lock_inventory,
    postgres_lock_reason, postgres_no_test_state_mutation, postgres_sql_shape_policy,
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
    type Run = fn(&empty_replay::Application<'_>, usize) -> Result<empty_replay::Probe>;
    let (run, unchecked): (Run, &str) = match request.rule.rule.as_str() {
        postgres_bounded_statements::RULE_ID => (
            postgres_bounded_statements::replay_probe,
            "row bounds were not checked",
        ),
        postgres_explicit_columns::RULE_ID => (
            postgres_explicit_columns::replay_probe,
            "SELECT * and RETURNING * widths were not checked",
        ),
        postgres_sql_shape_policy::RULE_ID => (
            postgres_sql_shape_policy::replay_probe,
            "table-dependent shapes were not checked",
        ),
        _ => return Ok(None),
    };
    empty_replay::run_probe_finding(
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
        run,
        unchecked,
    )
}
