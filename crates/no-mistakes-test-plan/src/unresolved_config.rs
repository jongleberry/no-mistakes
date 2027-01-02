use crate::prepared_plan::PreparedTestPlanRequest;
use anyhow::Result;
use no_mistakes_core::codebase::ts_resolver::TsConfigDiagnosticKind;
use no_mistakes_core::config::v2::schema::UnresolvedTestConfig;
use no_mistakes_core::tests::{PlanArgs, TestFramework, TestPlan, Warning};
use std::collections::BTreeSet;
mod diagnostic_kind;
#[cfg(test)]
mod diagnostic_kind_tests;
pub mod jest;
pub(super) mod runner_warnings;
mod storage_state;
pub use diagnostic_kind::warning_type;
pub(crate) use runner_warnings::apply_project_warnings;
pub use runner_warnings::apply_vitest_project_warnings;
pub(crate) const WARNING_TYPE: &str = "test-config-fallback";
#[doc(hidden)]
pub fn warning(file: String, line: u32, message: String) -> Warning {
    Warning {
        r#type: WARNING_TYPE.into(),
        file,
        line: Some(line),
        message: format!(
            "Test plan fell back because a runner config could not be read statically. {message}"
        ),
    }
}
pub(super) fn mark_fallback(plan: &mut TestPlan, reason: &str) {
    plan.fallback_triggered = true;
    plan.fallback_reason = Some(plan.fallback_reason.take().map_or_else(
        || reason.to_string(),
        |previous| format!("{previous}; {reason}"),
    ));
}

pub(super) fn diagnostics(plan: &TestPlan) -> impl Iterator<Item = String> + '_ {
    filter_diagnostics(plan, |w| w.r#type == WARNING_TYPE)
}

pub fn stderr_diagnostics(plan: &TestPlan) -> impl Iterator<Item = String> + '_ {
    filter_diagnostics(plan, |w| {
        matches!(
            w.r#type.as_str(),
            WARNING_TYPE | "project-include-empty" | "playwright-storage-state-unresolved"
        )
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

pub fn apply(
    args: &PlanArgs,
    prepared: &PreparedTestPlanRequest,
    plan: &mut TestPlan,
) -> Result<()> {
    jest::apply(args, prepared, plan);
    plan.warnings.extend(package_warnings(
        &prepared.root,
        &prepared.config,
        prepared.source_store(),
        Some(prepared),
        args.framework == Some(TestFramework::Cargo),
        &plan.changed_files,
    )?);
    if args.direct_test_owner {
        return Ok(());
    }
    if matches!(args.framework, None | Some(TestFramework::Playwright)) {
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
        runner_warnings::apply_vitest_plan_warnings(args, prepared, plan);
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
        let by_path = &discovered.matcher_fallback_projects_by_path;
        let warnings: BTreeSet<_> = plan
            .selected_tests
            .iter()
            .filter_map(|test| by_path.get(&self.root.join(&test.test_file)))
            .flatten()
            .flat_map(|&index| &projects[index].matcher_warnings)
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

pub fn package_warnings(
    root: &std::path::Path,
    config: &no_mistakes_core::config::v2::NoMistakesConfig,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    prepared: Option<&PreparedTestPlanRequest>,
    discovers_cargo: bool,
    files: &[String],
) -> Result<Vec<Warning>> {
    let mut warnings = Vec::new();
    for file in files {
        let path = no_mistakes_core::config::resolve(root, std::path::Path::new(file));
        let mut cargo = None;
        if let (true, Some(request)) = (file.ends_with(".rs"), prepared) {
            if !config.tests.rust.packages.is_empty() {
                cargo = Some(request.graph()?.rust_test_facts());
            } else if discovers_cargo
                && (request.prepared_test_projects.cargo_covers(&path)
                    || request
                        .graph()?
                        .rust_test_facts()
                        .owners_of(&path)
                        .is_some())
            {
                continue;
            }
        }
        if let Some(message) = no_mistakes_core::codebase::lang_frontends::package_scope::gap(
            root, config, &path, sources, cargo, None,
        ) {
            warnings.push(Warning {
                r#type: warning_type(TsConfigDiagnosticKind::UnconfiguredLanguage).into(),
                file: file.clone(),
                message,
                line: None,
            });
        }
    }
    Ok(warnings)
}
