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
    configs: &[(std::path::PathBuf, u32)],
    plan: &mut TestPlan,
) {
    let message = "Cannot determine all Vitest projects. Test selection may be incomplete. Use a static array of project configs or plain data without mutating initializers.";
    let entries = configs
        .iter()
        .map(|(path, line)| (path.as_path(), *line, message.to_string()));
    push_runner_warnings(
        root,
        entries,
        "Vitest projects could not be resolved statically",
        plan,
    );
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
    plan.fallback_triggered = true;
    plan.fallback_reason = Some(plan.fallback_reason.take().map_or_else(
        || reason.to_string(),
        |previous| format!("{previous}; {reason}"),
    ));
    plan.warnings
        .extend(iter.map(|(path, line, message)| Warning {
            r#type: super::WARNING_TYPE.into(),
            file: crate::tests::plan::relative_path(root, path),
            line: Some(line),
            message,
        }));
}
