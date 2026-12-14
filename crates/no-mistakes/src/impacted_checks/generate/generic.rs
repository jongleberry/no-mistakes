use super::super::CheckCommand;
use super::entrypoints::EntrypointReachability;
use crate::config::v2::schema::NoMistakesConfig;
use crate::tests::prepared_plan::PreparedTestPlanRequest;
use crate::tests::Warning;
use anyhow::Result;
use globset::GlobSet;
use std::collections::BTreeSet;

pub(in crate::tests::impacted_checks) fn generic_checks(
    config: &NoMistakesConfig,
    changed_files: &[String],
    missing: &BTreeSet<String>,
    skip_always: bool,
    request: Option<&PreparedTestPlanRequest>,
) -> Result<Vec<CheckCommand>> {
    let mut reachability = EntrypointReachability::new(request, missing);
    no_mistakes_impacted_checks::generic_checks(
        &config.checks.commands,
        changed_files,
        missing,
        skip_always,
        |file, set| reachability.matches_entrypoint(file, set),
    )
}

pub(in crate::tests::impacted_checks) fn merge_generic_checks(
    config: &NoMistakesConfig,
    test_checks: Vec<CheckCommand>,
    generic: Vec<CheckCommand>,
) -> Vec<CheckCommand> {
    no_mistakes_impacted_checks::merge_generic_checks(&config.checks.commands, test_checks, generic)
}

pub(super) fn build_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    no_mistakes_impacted_checks::build_globset(patterns)
}

pub(in crate::tests::impacted_checks) fn dedupe_warnings(warnings: Vec<Warning>) -> Vec<Warning> {
    no_mistakes_impacted_checks::dedupe_warnings(warnings)
}
