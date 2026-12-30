use super::{TestPlan, Warning};
use no_mistakes::codebase::ts_resolver::TsConfigDiagnosticKind;

pub(in crate::tests) fn warning_type(kind: TsConfigDiagnosticKind) -> &'static str {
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
        TsConfigDiagnosticKind::BuildOutputImportsSkipped => "build-output-imports-skipped",
        _ => return None,
    })
}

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
