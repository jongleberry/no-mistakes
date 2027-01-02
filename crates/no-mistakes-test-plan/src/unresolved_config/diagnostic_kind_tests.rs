use super::diagnostic_kind::warning_type;
use no_mistakes_core::codebase::ts_resolver::TsConfigDiagnosticKind as Kind;

fn assert_exhaustive(kind: Kind) -> &'static str {
    match kind {
        Kind::AmbiguousOwnership => "tsconfig-ambiguous-ownership",
        Kind::InvalidConfig => "tsconfig-invalid-config",
        Kind::InvalidExtends => "tsconfig-invalid-extends",
        Kind::InvalidReference => "tsconfig-invalid-reference",
        Kind::UnresolvedPlaywrightProjects => "test-config-fallback",
        Kind::PlaywrightNavigationLimit => "playwright-navigation-limit",
        Kind::DotnetMsbuildFallback => "dotnet-msbuild-fallback",
        Kind::SourceParseError => "source-parse-error",
        Kind::UnanalyzableGoSource => "unanalyzable-go-source",
        Kind::UnreadableSource => "unreadable-source",
        Kind::UnreadRustInclude => "unread-rust-include",
        Kind::UnconfiguredLanguage => "unconfigured-language",
        Kind::UnreadableLaunchFolder => "unreadable-launch-folder",
        Kind::JsdocImport => "jsdoc-import",
        Kind::ComputedImport => "computed-import",
        Kind::OmittedServerRoute => "omitted-server-route",
        Kind::UnplacedRustName => "unplaced-rust-name",
        Kind::UnprovenPythonReceiver => "unproven-python-receiver",
        Kind::DeletedEntrypoint => "deleted-entrypoint",
        Kind::MissingTraversalRoot => "missing-traversal-root",
        Kind::UnknownTypesVersion => "unknown-types-version",
        Kind::SwiftManifestIncomplete => "swift-manifest-incomplete",
        Kind::SwiftXcodeIncomplete => "swift-xcode-incomplete",
        Kind::EmptyQueueGlob => crate::queue_globs::WARNING_TYPE,
        Kind::UnreadableMarkdown => "unreadable-markdown",
        Kind::IncompleteCheckout => "incomplete-checkout",
        Kind::BuildOutputImportsSkipped => "build-output-imports-skipped",
        Kind::AngularConfigUnreadable => "angular-config-unreadable",
    }
}

#[test]
fn warning_type_covers_every_diagnostic_kind() {
    let kinds = [
        Kind::AmbiguousOwnership,
        Kind::InvalidConfig,
        Kind::InvalidExtends,
        Kind::InvalidReference,
        Kind::UnresolvedPlaywrightProjects,
        Kind::PlaywrightNavigationLimit,
        Kind::DotnetMsbuildFallback,
        Kind::SourceParseError,
        Kind::UnanalyzableGoSource,
        Kind::UnreadableSource,
        Kind::UnreadRustInclude,
        Kind::UnconfiguredLanguage,
        Kind::UnreadableLaunchFolder,
        Kind::JsdocImport,
        Kind::ComputedImport,
        Kind::OmittedServerRoute,
        Kind::UnplacedRustName,
        Kind::UnprovenPythonReceiver,
        Kind::DeletedEntrypoint,
        Kind::MissingTraversalRoot,
        Kind::UnknownTypesVersion,
        Kind::SwiftManifestIncomplete,
        Kind::SwiftXcodeIncomplete,
        Kind::EmptyQueueGlob,
        Kind::UnreadableMarkdown,
        Kind::IncompleteCheckout,
        Kind::BuildOutputImportsSkipped,
        Kind::AngularConfigUnreadable,
    ];
    for kind in kinds {
        assert_eq!(warning_type(kind), assert_exhaustive(kind));
    }
}
