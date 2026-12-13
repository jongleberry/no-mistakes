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
    }
}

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
    plan.warnings
        .iter()
        .filter(|warning| warning.r#type == WARNING_TYPE)
        .map(|warning| {
            format!(
                "{}:{}: {}",
                warning.file,
                warning.line.unwrap_or(1),
                warning.message
            )
        })
}

pub(super) fn stderr_diagnostics(plan: &TestPlan) -> impl Iterator<Item = String> + '_ {
    plan.warnings
        .iter()
        .filter(|warning| {
            warning.r#type == WARNING_TYPE || warning.r#type == "project-include-empty"
        })
        .map(|warning| {
            format!(
                "{}:{}: {}",
                warning.file,
                warning.line.unwrap_or(1),
                warning.message
            )
        })
}

pub(super) fn apply(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
) -> Result<()> {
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
    configs: &[(std::path::PathBuf, u32)],
    plan: &mut TestPlan,
) {
    apply_runner_project_warnings(
        root, configs, "Playwright projects could not be resolved statically",
        "Cannot determine all Playwright projects. Test selection may be incomplete. Use an inline array of project objects.", plan,
    );
}

pub(super) fn apply_vitest_project_warnings(
    root: &std::path::Path,
    configs: &[(std::path::PathBuf, u32)],
    plan: &mut TestPlan,
) {
    apply_runner_project_warnings(
        root, configs, "Vitest projects could not be resolved statically",
        "Cannot determine all Vitest projects. Test selection may be incomplete. Use a static array of project configs or plain data without mutating initializers.", plan,
    );
}

fn apply_runner_project_warnings(
    root: &std::path::Path,
    configs: &[(std::path::PathBuf, u32)],
    reason: &str,
    message: &str,
    plan: &mut TestPlan,
) {
    if configs.is_empty() {
        return;
    }
    plan.fallback_triggered = true;
    plan.fallback_reason = Some(plan.fallback_reason.take().map_or_else(
        || reason.to_string(),
        |previous| format!("{previous}; {reason}"),
    ));
    plan.warnings
        .extend(configs.iter().map(|(path, line)| Warning {
            r#type: WARNING_TYPE.into(),
            file: super::plan::relative_path(root, path),
            line: Some(*line),
            message: message.into(),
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
            .flat_map(|test| {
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
