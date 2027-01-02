use super::{mark_fallback, TestPlan, Warning};
use std::collections::BTreeSet;
use std::path::Path;
pub(crate) fn apply_project_warnings<'a>(
    root: &std::path::Path,
    configs: &[no_mistakes_core::codebase::playwright_hooks::UnresolvedPlaywrightProject],
    changes: impl Iterator<Item = &'a std::path::PathBuf>,
    deleted: &[std::path::PathBuf],
    patches: &[crate::diff_parser::DiffFile],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    plan: &mut TestPlan,
) {
    use no_mistakes_core::codebase::playwright_hooks::UnresolvedPlaywrightCause::StorageState;
    let entries = configs
        .iter()
        .filter(|issue| issue.cause != StorageState)
        .map(|issue| (issue.path.as_path(), issue.line, issue.plan_message()));
    push_runner_warnings(
        root,
        entries,
        Some("Playwright projects could not be resolved statically"),
        plan,
    );
    // Project discovery succeeded. An unknown dependency path is advisory
    // even when the caller rejects unresolved runner configurations.
    let mut paths = configs
        .iter()
        .filter(|issue| issue.cause == StorageState)
        .peekable();
    if paths.peek().is_some() {
        if super::storage_state::may_have_changed(changes, deleted, patches, sources) {
            mark_fallback(
                plan,
                "Playwright storageState paths could not be resolved statically",
            );
        }
        plan.warnings.extend(paths.map(|issue| Warning {
            r#type: "playwright-storage-state-unresolved".into(),
            file: no_mistakes_core::tests::plan::relative_path(root, &issue.path),
            line: Some(issue.line),
            message: issue.plan_message(),
        }));
    }
}

mod vitest;
pub use vitest::apply_vitest_project_warnings;

pub(super) fn apply_playwright_plan_warnings(
    args: &super::PlanArgs,
    prepared: &super::PreparedTestPlanRequest,
    plan: &mut TestPlan,
) {
    let entry_files = crate::entrypoint_diagnostics::entry_files(
        &prepared.root,
        &args.entrypoints,
        &args.entrypoint_symbols,
    )
    .collect::<Vec<_>>();
    apply_project_warnings(
        &prepared.root,
        &prepared.unresolved_playwright_projects(),
        prepared
            .collected
            .inventory_files
            .iter()
            .chain(&entry_files),
        &prepared.collected.deleted,
        &prepared.collected.diff_files,
        prepared.source_store(),
        plan,
    );
    super::playwright_missing::apply(prepared, plan);
}

pub(super) fn push_runner_warnings<'a>(
    root: &std::path::Path,
    entries: impl Iterator<Item = (&'a std::path::Path, u32, String)>,
    reason: Option<&str>,
    plan: &mut TestPlan,
) {
    let mut iter = entries.peekable();
    if iter.peek().is_none() {
        return;
    }
    if let Some(reason) = reason {
        mark_fallback(plan, reason);
    }
    plan.warnings
        .extend(iter.map(|(path, line, message)| Warning {
            r#type: super::WARNING_TYPE.into(),
            file: no_mistakes_core::tests::plan::relative_path(root, path),
            line: Some(line),
            message,
        }));
}

pub(super) fn apply_vitest_plan_warnings(
    args: &super::PlanArgs,
    prepared: &super::PreparedTestPlanRequest,
    plan: &mut TestPlan,
) {
    let seeds = crate::entrypoint_diagnostics::seed_files(&prepared.root, args).collect::<Vec<_>>();
    apply_vitest_project_warnings(
        &prepared.root,
        prepared.vitest_plan_gaps(),
        prepared
            .collected
            .inventory_files
            .iter()
            .chain(&prepared.collected.deleted)
            .chain(&seeds),
        || prepared.graph().ok(),
        plan,
    );
    let vitest_projects = prepared.setup_projects(super::TestFramework::Vitest);
    let alias_warnings =
        crate::configured_plan::vitest_alias_fallback::warnings(&prepared.root, vitest_projects);
    no_mistakes_core::tests::push_unique_warnings(&mut plan.warnings, alias_warnings);
    warn_filename_matches(prepared, plan);
    let files = vitest_projects
        .unwrap_or_default()
        .iter()
        // Standalone plans keep optional suite diagnostics in impact. Package
        // runs need the same warning whether discovered or explicitly listed.
        .filter_map(|project| {
            let file = project
                .additional_suites
                .iter()
                .filter_map(|suite| suite.unresolved.as_ref())
                .find_map(|(path, name)| (*name == "typecheck").then_some(path))?;
            let config = no_mistakes_core::integration_tests::project_config::resolve_config_path(
                &prepared.root,
                project.config.as_deref()?,
            );
            prepared
                .workspace_map
                .package_by_dir(config.parent()?)
                .map(|_| file)
        })
        .collect::<std::collections::BTreeSet<_>>();
    if !files.is_empty() {
        let reason = "Vitest test.typecheck could not be resolved statically";
        mark_fallback(plan, reason);
        plan.warnings.extend(files.into_iter().map(|file| Warning {
            r#type: super::WARNING_TYPE.into(),
            file: file.clone(),
            line: None,
            message: format!(
                "{reason}. Run the full Vitest project with type checking to cover missed tests."
            ),
        }));
    }
}

fn warn_filename_matches(prepared: &super::PreparedTestPlanRequest, plan: &mut TestPlan) {
    let vitest = &prepared.config.tests.vitest;
    if vitest.configs.is_some() || vitest.working_directories.is_empty() {
        return;
    }
    let dirs = vitest
        .working_directories
        .values()
        .map(Path::new)
        .collect::<BTreeSet<_>>();
    let reason = "Vitest filename discovery retained tests outside the inferred package config";
    let mut fallback = false;
    for test in &plan.selected_tests {
        let missing_cfg = test
            .targets
            .iter()
            .any(|t| t.runner == "vitest" && t.config.is_none());
        let under_dir = Path::new(&test.test_file)
            .ancestors()
            .any(|d| dirs.contains(d));
        if missing_cfg && under_dir {
            fallback = true;
            plan.warnings.push(Warning {
                r#type: "vitest-filename-fallback".into(),
                file: test.test_file.clone(),
                line: None,
                message: format!("{reason}. The default command may miss this file. List all runner configs in tests.vitest.configs and set their workingDirectories."),
            });
        }
    }
    if fallback {
        mark_fallback(plan, reason);
    }
}
