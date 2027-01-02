use no_mistakes_core::codebase::ts_resolver::TsConfigDiagnosticKind;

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
        TsConfigDiagnosticKind::PlaywrightNavigationLimit => "playwright-navigation-limit",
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
        TsConfigDiagnosticKind::EmptyQueueGlob => crate::queue_globs::WARNING_TYPE,
        TsConfigDiagnosticKind::UnreadableMarkdown => "unreadable-markdown",
        TsConfigDiagnosticKind::IncompleteCheckout => "incomplete-checkout",
        TsConfigDiagnosticKind::BuildOutputImportsSkipped => "build-output-imports-skipped",
        TsConfigDiagnosticKind::AngularConfigUnreadable => "angular-config-unreadable",
        _ => return None,
    })
}
