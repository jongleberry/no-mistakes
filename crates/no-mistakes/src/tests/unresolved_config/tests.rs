use super::warning_type;
use no_mistakes::codebase::ts_resolver::TsConfigDiagnosticKind as Kind;

#[test]
fn warning_type_maps_every_tsconfig_diagnostic_kind() {
    for (kind, expected) in [
        (Kind::AmbiguousOwnership, "tsconfig-ambiguous-ownership"),
        (Kind::InvalidConfig, "tsconfig-invalid-config"),
        (Kind::InvalidExtends, "tsconfig-invalid-extends"),
        (Kind::InvalidReference, "tsconfig-invalid-reference"),
        (Kind::UnresolvedPlaywrightProjects, "test-config-fallback"),
        (Kind::DotnetMsbuildFallback, "dotnet-msbuild-fallback"),
        (Kind::SourceParseError, "source-parse-error"),
        (Kind::UnanalyzableGoSource, "unanalyzable-go-source"),
        (Kind::UnreadableSource, "unreadable-source"),
        (Kind::UnreadRustInclude, "unread-rust-include"),
        (Kind::UnconfiguredLanguage, "unconfigured-language"),
        (Kind::UnreadableLaunchFolder, "unreadable-launch-folder"),
        (Kind::ComputedImport, "computed-import"),
        (Kind::OmittedServerRoute, "omitted-server-route"),
        (Kind::UnplacedRustName, "unplaced-rust-name"),
        (Kind::UnprovenPythonReceiver, "unproven-python-receiver"),
        (Kind::DeletedEntrypoint, "deleted-entrypoint"),
        (Kind::MissingTraversalRoot, "missing-traversal-root"),
        (Kind::UnknownTypesVersion, "unknown-types-version"),
        (Kind::SwiftManifestIncomplete, "swift-manifest-incomplete"),
        (Kind::SwiftXcodeIncomplete, "swift-xcode-incomplete"),
        (Kind::EmptyQueueGlob, "empty-queue-glob"),
        (Kind::UnreadableMarkdown, "unreadable-markdown"),
        (Kind::IncompleteCheckout, "incomplete-checkout"),
        (
            Kind::BuildOutputImportsSkipped,
            "build-output-imports-skipped",
        ),
    ] {
        assert_eq!(warning_type(kind), expected, "{kind:?}");
    }
}
