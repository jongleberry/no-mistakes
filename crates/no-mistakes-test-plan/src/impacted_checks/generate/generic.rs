use super::super::CheckCommand;
use super::entrypoints::EntrypointReachability;
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::task_inputs::{CompiledTaskInputs, TaskInputView};
use no_mistakes_core::tests::Warning;
use std::collections::BTreeSet;
use std::path::Path;

pub(in crate::impacted_checks) fn generic_checks(
    task_input_context: Option<(&Path, &SourceStore)>,
    config: &NoMistakesConfig,
    changed_files: &[String],
    missing: &BTreeSet<String>,
    skip_always: bool,
    request: Option<&PreparedTestPlanRequest>,
) -> Result<(Vec<CheckCommand>, Vec<Warning>)> {
    let mut warnings = Vec::new();
    let compiled_task_inputs: Vec<Option<CompiledTaskInputs>> = match task_input_context {
        Some((root, sources))
            if !changed_files.is_empty()
                && config
                    .checks
                    .commands
                    .iter()
                    .any(|def| !def.task_inputs.is_empty()) =>
        {
            let cache = TaskInputView::new(root, sources);
            config
                .checks
                .commands
                .iter()
                .map(|def| {
                    if def.task_inputs.is_empty() || (skip_always && def.always) {
                        return None;
                    }
                    let compiled = cache.compile(&def.task_inputs);
                    warnings.extend(compiled.warnings().iter().cloned());
                    Some(compiled)
                })
                .collect()
        }
        _ => Vec::new(),
    };

    let mut reachability = EntrypointReachability::new(request, missing);
    let checks = no_mistakes_impacted_checks::generic_checks_with_task_inputs(
        &config.checks.commands,
        changed_files,
        missing,
        skip_always,
        |file, set| reachability.matches_entrypoint(file, set),
        |index, file| {
            Ok(compiled_task_inputs
                .get(index)
                .and_then(Option::as_ref)
                .is_some_and(|compiled| compiled.matches(file)))
        },
    )?;
    Ok((checks, warnings))
}

pub(in crate::impacted_checks) fn merge_generic_checks(
    config: &NoMistakesConfig,
    test_checks: Vec<CheckCommand>,
    generic: Vec<CheckCommand>,
) -> Vec<CheckCommand> {
    no_mistakes_impacted_checks::merge_generic_checks(&config.checks.commands, test_checks, generic)
}

pub(super) fn build_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    no_mistakes_impacted_checks::build_globset(patterns)
}

pub(in crate::impacted_checks) fn dedupe_warnings(warnings: Vec<Warning>) -> Vec<Warning> {
    no_mistakes_impacted_checks::dedupe_warnings(warnings)
}
