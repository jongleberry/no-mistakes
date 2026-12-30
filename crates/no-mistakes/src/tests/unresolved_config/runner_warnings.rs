use super::{TestPlan, Warning};

pub(in crate::tests) fn apply_project_warnings(
    root: &std::path::Path,
    configs: &[no_mistakes::codebase::playwright_hooks::UnresolvedPlaywrightProject],
    plan: &mut TestPlan,
) {
    let entries = configs
        .iter()
        .map(|issue| (issue.path.as_path(), issue.line, issue.plan_message()));
    push_runner_warnings(
        root,
        entries,
        "Playwright projects could not be resolved statically",
        plan,
    );
}

pub(in crate::tests) fn apply_vitest_project_warnings(
    root: &std::path::Path,
    gaps: &no_mistakes::integration_tests::runner_config::VitestPlanGaps,
    plan: &mut TestPlan,
) {
    let message = no_mistakes::codebase::rules::UNRESOLVED_VITEST_PROJECTS;
    let entries = gaps
        .projects
        .iter()
        .map(|(path, line)| (path.as_path(), *line, message.to_string()));
    push_runner_warnings(
        root,
        entries,
        "Vitest projects could not be resolved statically",
        plan,
    );
    let reason = "Vitest includeSource discovery is incomplete";
    let entries = gaps.sources.iter().map(|(path, line)| {
        (path.as_path(), *line, format!("{reason}. Some patterns or imports could not be resolved. Run the full Vitest project to cover missed tests."))
    });
    push_runner_warnings(root, entries, reason, plan);
}

pub(super) fn push_runner_warnings<'a>(
    root: &std::path::Path,
    entries: impl Iterator<Item = (&'a std::path::Path, u32, String)>,
    reason: &str,
    plan: &mut TestPlan,
) {
    let mut iter = entries.peekable();
    if iter.peek().is_none() {
        return;
    }
    mark_fallback(plan, reason);
    plan.warnings
        .extend(iter.map(|(path, line, message)| Warning {
            r#type: super::WARNING_TYPE.into(),
            file: crate::tests::plan::relative_path(root, path),
            line: Some(line),
            message,
        }));
}

fn mark_fallback(plan: &mut TestPlan, reason: &str) {
    plan.fallback_triggered = true;
    plan.fallback_reason = Some(plan.fallback_reason.take().map_or_else(
        || reason.to_string(),
        |previous| format!("{previous}; {reason}"),
    ));
}

pub(super) fn apply_vitest_plan_warnings(
    prepared: &super::PreparedTestPlanRequest,
    plan: &mut TestPlan,
) {
    apply_vitest_project_warnings(&prepared.root, prepared.vitest_plan_gaps(), plan);
    let files = prepared
        .setup_projects(super::TestFramework::Vitest)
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
            let config = no_mistakes::integration_tests::project_config::resolve_config_path(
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
