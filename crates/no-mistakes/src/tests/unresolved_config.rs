use super::prepared_plan::PreparedTestPlanRequest;
use super::{PlanArgs, TestFramework, TestPlan, Warning};
use crate::config::v2::schema::UnresolvedTestConfig;
use anyhow::Result;
use std::collections::BTreeSet;

use no_mistakes::codebase::ts_resolver::TsConfigDiagnosticKind;

pub(super) fn warning_type(kind: TsConfigDiagnosticKind) -> &'static str {
    match kind {
        TsConfigDiagnosticKind::AmbiguousOwnership => "tsconfig-ambiguous-ownership",
        TsConfigDiagnosticKind::InvalidConfig => "tsconfig-invalid-config",
        TsConfigDiagnosticKind::InvalidExtends => "tsconfig-invalid-extends",
        TsConfigDiagnosticKind::InvalidReference => "tsconfig-invalid-reference",
        TsConfigDiagnosticKind::UnresolvedPlaywrightProjects => WARNING_TYPE,
        TsConfigDiagnosticKind::DotnetMsbuildFallback => "dotnet-msbuild-fallback",
        TsConfigDiagnosticKind::UnanalyzableGoSource => "unanalyzable-go-source",
        TsConfigDiagnosticKind::UnreadRustInclude => "unread-rust-include",
        TsConfigDiagnosticKind::UnreadableLaunchFolder => "unreadable-launch-folder",
        TsConfigDiagnosticKind::EmptyQueueGlob => super::queue_globs::WARNING_TYPE,
    }
}

pub(super) mod jest;
const WARNING_TYPE: &str = "test-config-fallback";

pub(super) fn warning(file: String, line: u32, message: String) -> Warning {
    Warning {
        r#type: WARNING_TYPE.into(),
        file,
        line: Some(line),
        message: format!(
            "Test plan fell back because a runner config could not be read statically. {message}"
        ),
    }
}

pub(super) fn diagnostics(plan: &TestPlan) -> impl Iterator<Item = String> + '_ {
    filter_diagnostics(plan, |w| w.r#type == WARNING_TYPE)
}

pub(super) fn stderr_diagnostics(plan: &TestPlan) -> impl Iterator<Item = String> + '_ {
    filter_diagnostics(plan, |w| {
        w.r#type == WARNING_TYPE || w.r#type == "project-include-empty"
    })
}

fn filter_diagnostics<'a>(
    plan: &'a TestPlan,
    keep: impl Fn(&Warning) -> bool + 'a,
) -> impl Iterator<Item = String> + 'a {
    plan.warnings
        .iter()
        .filter(move |w| keep(w))
        .map(|w| format!("{}:{}: {}", w.file, w.line.unwrap_or(1), w.message))
}

pub(super) fn apply(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
) -> Result<()> {
    jest::apply(args, prepared, plan);
    if args.direct_test_owner {
        return Ok(());
    }
    if matches!(args.framework, None | Some(TestFramework::Playwright)) {
        apply_project_warnings(
            &prepared.root,
            &prepared.unresolved_playwright_projects(),
            plan,
        );
        let warnings = prepared.playwright_matcher_fallbacks(plan)?;
        if !warnings.is_empty() {
            plan.fallback_triggered = true;
            let reason = "Playwright test matchers could not be resolved statically";
            let combined = plan.fallback_reason.take().map_or_else(
                || reason.to_string(),
                |existing| format!("{existing}; {reason}"),
            );
            plan.fallback_reason = Some(combined);
            plan.warnings.extend(warnings);
        }
    }
    if matches!(args.framework, None | Some(TestFramework::Vitest)) {
        apply_vitest_project_warnings(&prepared.root, &prepared.unresolved_vitest_projects(), plan);
    }
    if args
        .unresolved_config
        .unwrap_or(prepared.config.test_plan.unresolved_config)
        == UnresolvedTestConfig::Error
    {
        let diagnostics = diagnostics(plan).collect::<Vec<_>>();
        if !diagnostics.is_empty() {
            anyhow::bail!("{}", diagnostics.join("\n"));
        }
    }
    Ok(())
}

pub(super) fn apply_project_warnings(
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

pub(super) fn apply_vitest_project_warnings(
    root: &std::path::Path,
    configs: &[(std::path::PathBuf, u32)],
    plan: &mut TestPlan,
) {
    let message = no_mistakes::codebase::rules::UNRESOLVED_VITEST_PROJECTS;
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

fn push_runner_warnings<'a>(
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
            r#type: WARNING_TYPE.into(),
            file: super::plan::relative_path(root, path),
            line: Some(line),
            message,
        }));
}

impl PreparedTestPlanRequest {
    fn playwright_matcher_fallbacks(&self, plan: &TestPlan) -> Result<Vec<Warning>> {
        let Some(projects) = self.playwright_projects() else {
            return Ok(Vec::new());
        };
        if plan.selected_tests.is_empty()
            || projects
                .iter()
                .all(|project| project.matcher_warnings.is_empty())
        {
            return Ok(Vec::new());
        }
        let discovered = self.discover_tests(TestFramework::Playwright)?;
        let fallback_project_indices = plan
            .selected_tests
            .iter()
            .filter_map(|test| {
                discovered
                    .matcher_fallback_projects_by_path
                    .get(&self.root.join(&test.test_file))
            })
            .flatten()
            .copied()
            .collect::<BTreeSet<_>>();
        let warnings = fallback_project_indices
            .into_iter()
            .flat_map(|index| &projects[index].matcher_warnings)
            .map(|pattern| {
                (
                    super::plan::relative_path(&self.root, &pattern.path),
                    pattern.line as u32,
                    format!(
                        "Playwright `{}` expression `{}` could not be resolved statically. Use literal string globs or supported regular expression literals.",
                        pattern.property,
                        pattern.expression.escape_debug(),
                    ),
                )
            })
            .collect::<BTreeSet<_>>();
        Ok(warnings
            .into_iter()
            .map(|(file, line, message)| warning(file, line, message))
            .collect())
    }
}
