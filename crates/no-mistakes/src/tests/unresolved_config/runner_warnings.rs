use super::{TestPlan, Warning};
use no_mistakes::codebase::ts_resolver::TsConfigDiagnosticKind;

pub fn warning_type(kind: TsConfigDiagnosticKind) -> &'static str {
    config_or_source_warning_type(kind)
        .or_else(|| extra_warning_type(kind))
        .expect("every TsConfigDiagnosticKind has a warning type")
}

fn config_or_source_warning_type(kind: TsConfigDiagnosticKind) -> Option<&'static str> {
    Some(match kind {
        TsConfigDiagnosticKind::AmbiguousOwnership => "tsconfig-ambiguous-ownership",
        TsConfigDiagnosticKind::InvalidConfig => "tsconfig-invalid-config",
        TsConfigDiagnosticKind::InvalidExtends => "tsconfig-invalid-extends",
        TsConfigDiagnosticKind::InvalidReference => "tsconfig-invalid-reference",
        TsConfigDiagnosticKind::UnresolvedPlaywrightProjects => super::WARNING_TYPE,
        TsConfigDiagnosticKind::DotnetMsbuildFallback => "dotnet-msbuild-fallback",
        TsConfigDiagnosticKind::SourceParseError => "source-parse-error",
        TsConfigDiagnosticKind::UnanalyzableGoSource => "unanalyzable-go-source",
        TsConfigDiagnosticKind::UnreadableSource => "unreadable-source",
        TsConfigDiagnosticKind::UnreadRustInclude => "unread-rust-include",
        TsConfigDiagnosticKind::UnconfiguredLanguage => "unconfigured-language",
        TsConfigDiagnosticKind::UnreadableLaunchFolder => "unreadable-launch-folder",
        TsConfigDiagnosticKind::JsdocImport => "jsdoc-import",
        _ => return None,
    })
}

fn extra_warning_type(kind: TsConfigDiagnosticKind) -> Option<&'static str> {
    Some(match kind {
        TsConfigDiagnosticKind::ComputedImport => "computed-import",
        TsConfigDiagnosticKind::OmittedServerRoute => "omitted-server-route",
        TsConfigDiagnosticKind::UnplacedRustName => "unplaced-rust-name",
        TsConfigDiagnosticKind::UnprovenPythonReceiver => "unproven-python-receiver",
        TsConfigDiagnosticKind::DeletedEntrypoint => "deleted-entrypoint",
        TsConfigDiagnosticKind::MissingTraversalRoot => "missing-traversal-root",
        TsConfigDiagnosticKind::UnknownTypesVersion => "unknown-types-version",
        TsConfigDiagnosticKind::SwiftManifestIncomplete => "swift-manifest-incomplete",
        TsConfigDiagnosticKind::SwiftXcodeIncomplete => "swift-xcode-incomplete",
        TsConfigDiagnosticKind::EmptyQueueGlob => super::super::queue_globs::WARNING_TYPE,
        TsConfigDiagnosticKind::UnreadableMarkdown => "unreadable-markdown",
        TsConfigDiagnosticKind::IncompleteCheckout => "incomplete-checkout",
        TsConfigDiagnosticKind::AutoImportDeclaration => "auto-import-declaration",
        TsConfigDiagnosticKind::BuildOutputImportsSkipped => "build-output-imports-skipped",
        _ => return None,
    })
}

pub fn apply_project_warnings(
    root: &std::path::Path,
    configs: &[no_mistakes::codebase::playwright_hooks::UnresolvedPlaywrightProject],
    plan: &mut TestPlan,
) {
    use no_mistakes::codebase::playwright_hooks::UnresolvedPlaywrightCause::StorageState;
    let entries = configs
        .iter()
        .filter(|issue| issue.cause != StorageState)
        .map(|issue| (issue.path.as_path(), issue.line, issue.plan_message()));
    push_runner_warnings(
        root,
        entries,
        "Playwright projects could not be resolved statically",
        plan,
    );
    // Project discovery succeeded. An unknown dependency path is advisory
    // even when the caller rejects unresolved runner configurations.
    let mut paths = configs
        .iter()
        .filter(|issue| issue.cause == StorageState)
        .peekable();
    if paths.peek().is_some() {
        mark_fallback(
            plan,
            "Playwright storageState paths could not be resolved statically",
        );
        plan.warnings.extend(paths.map(|issue| Warning {
            r#type: "playwright-storage-state-unresolved".into(),
            file: crate::tests::plan::relative_path(root, &issue.path),
            line: Some(issue.line),
            message: issue.plan_message(),
        }));
    }
}

pub fn apply_vitest_project_warnings(
    root: &std::path::Path,
    gaps: &no_mistakes::integration_tests::runner_config::VitestPlanGaps,
    plan: &mut TestPlan,
) {
    let message = no_mistakes::codebase::rules::UNRESOLVED_VITEST_PROJECTS;
    let mut entries = gaps
        .projects
        .iter()
        .map(|(path, line)| (path.as_path(), (*line, message.to_owned())))
        .collect::<std::collections::BTreeMap<_, _>>();
    for (path, key) in &gaps.patterns {
        let (_, detail) = entries
            .entry(path.as_path())
            .or_insert_with(|| (1, String::new()));
        if !detail.is_empty() {
            detail.push(' ');
        }
        let kind = if matches!(*key, "setupFiles" | "globalSetup") {
            "entries"
        } else {
            "patterns"
        };
        detail.push_str(&format!("Cannot resolve all Vitest `{key}` {kind}."));
    }
    push_runner_warnings(
        root,
        entries
            .into_iter()
            .map(|(path, (line, text))| (path, line, text)),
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
    warn_filename_matches(prepared, plan);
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

fn warn_filename_matches(prepared: &super::PreparedTestPlanRequest, plan: &mut TestPlan) {
    let vitest = &prepared.config.tests.vitest;
    if vitest.configs.is_some() || vitest.working_directories.is_empty() {
        return;
    }
    let dirs = vitest
        .working_directories
        .values()
        .map(std::path::Path::new)
        .collect::<std::collections::BTreeSet<_>>();
    let reason = "Vitest filename discovery retained tests outside the inferred package config";
    let mut fallback = false;
    for test in &plan.selected_tests {
        if test
            .targets
            .iter()
            .any(|target| target.runner == "vitest" && target.config.is_none())
            && std::path::Path::new(&test.test_file)
                .ancestors()
                .any(|dir| dirs.contains(dir))
        {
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
