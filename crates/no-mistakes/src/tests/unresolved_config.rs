use super::{prepared_plan::PreparedTestPlanRequest, PlanArgs, TestFramework, TestPlan, Warning};
use crate::config::v2::schema::UnresolvedTestConfig;
use anyhow::Result;
use no_mistakes::codebase::ts_resolver::TsConfigDiagnosticKind;
use std::collections::BTreeSet;

pub(super) fn warning_type(kind: TsConfigDiagnosticKind) -> &'static str {
    match kind {
        TsConfigDiagnosticKind::AmbiguousOwnership => "tsconfig-ambiguous-ownership",
        TsConfigDiagnosticKind::InvalidConfig => "tsconfig-invalid-config",
        TsConfigDiagnosticKind::InvalidExtends => "tsconfig-invalid-extends",
        TsConfigDiagnosticKind::InvalidReference => "tsconfig-invalid-reference",
        TsConfigDiagnosticKind::UnresolvedPlaywrightProjects => WARNING_TYPE,
        TsConfigDiagnosticKind::DotnetMsbuildFallback => "dotnet-msbuild-fallback",
        TsConfigDiagnosticKind::SourceParseError => "source-parse-error",
        TsConfigDiagnosticKind::UnanalyzableGoSource => "unanalyzable-go-source",
        TsConfigDiagnosticKind::UnreadableSource => "unreadable-source",
        TsConfigDiagnosticKind::UnreadRustInclude => "unread-rust-include",
        TsConfigDiagnosticKind::UnconfiguredLanguage => "unconfigured-language",
        TsConfigDiagnosticKind::UnreadableLaunchFolder => "unreadable-launch-folder",
        TsConfigDiagnosticKind::JsdocImport => "jsdoc-import",
        TsConfigDiagnosticKind::ComputedImport => "computed-import",
        TsConfigDiagnosticKind::OmittedServerRoute => "omitted-server-route",
        TsConfigDiagnosticKind::UnplacedRustName => "unplaced-rust-name",
        TsConfigDiagnosticKind::UnprovenPythonReceiver => "unproven-python-receiver",
        TsConfigDiagnosticKind::DeletedEntrypoint => "deleted-entrypoint",
        TsConfigDiagnosticKind::MissingTraversalRoot => "missing-traversal-root",
        TsConfigDiagnosticKind::UnknownTypesVersion => "unknown-types-version",
        TsConfigDiagnosticKind::SwiftManifestIncomplete => "swift-manifest-incomplete",
        TsConfigDiagnosticKind::SwiftXcodeIncomplete => "swift-xcode-incomplete",
        TsConfigDiagnosticKind::EmptyQueueGlob => super::queue_globs::WARNING_TYPE,
        TsConfigDiagnosticKind::UnreadableMarkdown => "unreadable-markdown",
        TsConfigDiagnosticKind::IncompleteCheckout => "incomplete-checkout",
        TsConfigDiagnosticKind::BuildOutputImportsSkipped => "build-output-imports-skipped",
    }
}
pub(super) mod jest;
pub(super) mod runner_warnings;
pub(in crate::tests) use runner_warnings::{apply_project_warnings, apply_vitest_project_warnings};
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
    plan.warnings.extend(package_warnings(
        &prepared.root,
        &prepared.config,
        &prepared.visible_paths.source_store_for(&prepared.root),
        Some(prepared),
        args.framework == Some(TestFramework::Cargo),
        &plan.changed_files,
    )?);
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
        apply_vitest_project_warnings(&prepared.root, prepared.vitest_plan_gaps(), plan);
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

pub(crate) fn package_warnings(
    root: &std::path::Path,
    config: &crate::config::v2::NoMistakesConfig,
    sources: &crate::codebase::ts_source::SourceStore,
    prepared: Option<&PreparedTestPlanRequest>,
    discovers_cargo: bool,
    files: &[String],
) -> Result<Vec<Warning>> {
    let mut warnings = Vec::new();
    for file in files {
        let path = crate::config::resolve(root, std::path::Path::new(file));
        let mut cargo = None;
        if file.ends_with(".rs") {
            if let Some(request) = prepared {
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
        }
        if let Some(message) = crate::codebase::lang_frontends::package_scope::gap(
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
