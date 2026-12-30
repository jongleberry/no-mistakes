use super::*;

fn fixture() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/swift-test-plan/fixture"),
    )
}

fn report() -> SwiftReport {
    analyze_project(&fixture(), None).expect("swift fixture should analyze")
}

const ENDPOINT: &str = "swift-clients/core/Sources/ExampleAPI/Endpoint.swift";

#[test]
fn analyze_project_reuses_one_discovery_and_swift_fact_collection() {
    assert!(!report().importers(ENDPOINT).is_empty());

    let source = include_str!("../swift_api.rs");
    let analyze_body = source
        .split("pub fn analyze_project(root: &Path, config_path: Option<&Path>)")
        .nth(1)
        .and_then(|source| source.split("impl SwiftReport").next())
        .expect("swift analyze_project body");

    assert_eq!(analyze_body.matches("VisiblePathSnapshot::new").count(), 1);
    assert_eq!(
        analyze_body.matches("discover_files_from_visible(").count(),
        1
    );
    assert_eq!(
        analyze_body
            .matches("collect_swift_facts_with_config(")
            .count(),
        1
    );
    assert_eq!(
        analyze_body
            .matches("build_with_plan_files_prepared_config_and_swift_facts(")
            .count(),
        1
    );
    assert!(!analyze_body.contains("build_with_plan_files_prepared_config("));
}

#[test]
fn importers_lists_files_that_import_the_target() {
    let report = report();
    let rows = report.importers(ENDPOINT);
    let files: Vec<&str> = rows.iter().map(|row| row.file.as_str()).collect();
    assert!(files
        .iter()
        .any(|f| f.ends_with("ExampleCore/APIClient.swift")));
    assert!(files
        .iter()
        .any(|f| f.ends_with("ExampleCoreTests/APIClientTests.swift")));
    assert!(rows.iter().all(|row| row.depth >= 1));
}

#[test]
fn importers_unknown_file_is_empty() {
    assert!(report()
        .importers("swift-clients/core/Sources/None.swift")
        .is_empty());
}

#[test]
fn swift_query_rejects_mistyped_file_but_allows_existing_file() {
    let report = report();
    assert!(report
        .validate_query_file("swift-clients/core/Sources/None.swift")
        .is_err());
    assert!(report.validate_query_file(ENDPOINT).is_ok());
}

#[test]
fn test_targets_reports_covering_test_target_and_command() {
    let report = report();
    let rows = report.test_targets(ENDPOINT);
    let row = rows
        .iter()
        .find(|row| row.target == "ExampleCoreTests")
        .expect("ExampleCoreTests should cover Endpoint.swift");
    assert!(row.package.ends_with("swift-clients/core"));
    // The package path and the anchored, escaped regex filter are both quoted.
    assert!(row.command.contains(
        "swift test --package-path 'swift-clients/core' --filter '^ExampleCoreTests\\.'"
    ));
}

#[test]
fn test_targets_includes_the_queried_test_files_own_target() {
    let report = report();
    let rows =
        report.test_targets("swift-clients/core/Tests/ExampleCoreTests/APIClientTests.swift");
    assert!(rows.iter().any(|row| row.target == "ExampleCoreTests"));
}

#[test]
fn analyze_project_without_packages_has_no_swift_edges() {
    let root = fixture().join("backend");
    assert!(root.is_dir());
    let report = analyze_project(&root, None).expect("analyze");
    assert!(report.importers("anything.swift").is_empty());
    assert!(report.test_targets("anything.swift").is_empty());
}

#[test]
fn analyze_project_propagates_missing_explicit_config() {
    let result = analyze_project(&fixture(), Some(Path::new("/no/such/no-mistakes.yml")));
    assert!(result.is_err());
}

#[test]
fn analyze_project_uses_one_snapshot_and_one_swift_fact_collection() {
    assert!(!report().importers(ENDPOINT).is_empty());
    let source = include_str!("../swift_api.rs");
    let analyze = source
        .split("pub fn analyze_project(")
        .nth(1)
        .and_then(|source| source.split("impl SwiftReport").next())
        .expect("Swift analyze_project body");

    assert_eq!(analyze.matches("VisiblePathSnapshot::new(").count(), 1);
    assert_eq!(analyze.matches("discover_files_from_visible(").count(), 1);
    assert_eq!(
        analyze.matches("collect_swift_facts_with_config(").count(),
        1
    );
    assert_eq!(
        analyze
            .matches("build_with_plan_files_prepared_config_and_swift_facts(")
            .count(),
        1
    );
    assert!(!analyze.contains("build_with_plan_and_config("));
}

#[test]
fn test_command_handles_root_and_named_packages() {
    assert_eq!(test_command("", "T", None), "swift test --filter '^T\\.'");
    assert_eq!(test_command(".", "T", None), "swift test --filter '^T\\.'");
    assert_eq!(
        test_command("pkg/core", "T", None),
        "swift test --package-path 'pkg/core' --filter '^T\\.'"
    );
}

#[test]
fn test_command_escapes_regex_metacharacters() {
    assert_eq!(
        test_command("pkg", "App.Tests", None),
        "swift test --package-path 'pkg' --filter '^App\\.Tests\\.'"
    );
}

#[test]
fn test_command_escapes_quotes_in_package_path() {
    assert_eq!(
        test_command("bob's app", "T", None),
        "swift test --package-path 'bob'\\''s app' --filter '^T\\.'"
    );
}

#[test]
fn test_command_quotes_declared_base_argv() {
    let base = [
        "/opt/Swift 6.3/usr/bin/swift".to_string(),
        "test".to_string(),
    ];
    assert_eq!(
        test_command("pkg", "T", Some(&base)),
        "'/opt/Swift 6.3/usr/bin/swift' test --package-path 'pkg' --filter '^T\\.'"
    );
}

#[test]
fn test_targets_use_declared_base_commands() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/swift-native-topology/fixture"),
    );
    let config = root.join("runner-argv.no-mistakes.yml");
    let report = analyze_project(&root, Some(&config)).expect("swift fixture should analyze");
    let rows = report.test_targets("swift-clients/core/Sources/ExampleCore/APIClient.swift");
    let command = |target: &str| {
        rows.iter()
            .find(|row| row.target == target)
            .unwrap_or_else(|| panic!("{target} missing"))
            .command
            .as_str()
    };
    assert_eq!(
        command("ExampleAndroidTests"),
        "'host'\\''s swift' test --package-path 'swift-clients/android' --filter '^ExampleAndroidTests\\.'"
    );
    assert_eq!(
        command("ExampleCoreTests"),
        "swift test --package-path 'swift-clients/core' --filter '^ExampleCoreTests\\.'"
    );
}

#[test]
fn rel_and_base_command_in_normalize_portable_swift_package_keys() {
    let base = fixture();
    let pkg = base.join("swift-clients").join("core");
    assert_eq!(report().rel(&pkg), "swift-clients/core");

    let mut commands = BTreeMap::new();
    commands.insert(
        r"swift-clients\core\".to_string(),
        vec!["custom-swift".to_string(), "test".to_string()],
    );
    let expected = ["custom-swift".to_string(), "test".to_string()];
    assert_eq!(
        SwiftConfig::base_command_in(&commands, "swift-clients/core"),
        Some(expected.as_slice())
    );
}

fn xcode_fixture(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

#[test]
fn shared_swiftpm_and_xcode_file_preserves_both_ownerships() {
    let root = xcode_fixture("swift-xcode-shared-file");
    let shared = "Packages/CoreKit/Sources/CoreKit/Shared.swift";
    let report = analyze_project(&root, None).expect("analyze shared-file fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    let targets_report = report.test_targets_report(shared);
    assert!(targets_report.warnings.is_empty());
    let target_names: Vec<&str> = targets_report
        .test_targets
        .iter()
        .map(|row| row.target.as_str())
        .collect();
    assert!(
        target_names.contains(&"AppTests"),
        "missing Xcode target AppTests: {targets_report:?}"
    );
    assert!(
        target_names.contains(&"CoreKitTests"),
        "missing SwiftPM target CoreKitTests: {targets_report:?}"
    );

    let plan = crate::tests::plan::detailed_plan(&crate::tests::PlanArgs {
        framework: Some(crate::tests::TestFramework::Swift),
        root: root.clone(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: vec![root.join(shared)],
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pre-push".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: Some(false),
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
    })
    .expect("generate plan for shared file");
    let selected: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(
        selected,
        vec![
            "Packages/CoreKit/Tests/CoreKitTests/SharedTests.swift",
            "ios/Tests/AppTests.swift",
        ]
    );
}

#[test]
fn swift_report_surfaces_xcode_warnings_for_broken_fixture() {
    let root = xcode_fixture("swift-xcode-broken");
    let report = analyze_project(&root, None).expect("analyze broken fixture");
    assert!(
        report
            .warnings()
            .iter()
            .any(|w| w.r#type == "swift-xcode-incomplete"
                && w.file.contains("Broken.xcodeproj/project.pbxproj")),
        "expected pbxproj warning: {:?}",
        report.warnings()
    );
    let importers = report.importers_report("ios/SampleTests.swift");
    let targets = report.test_targets_report("ios/SampleTests.swift");
    assert_eq!(importers.warnings, report.warnings());
    assert_eq!(targets.warnings, report.warnings());
}

#[test]
fn xcode_loaded_local_swiftpm_package_sets_package_path_on_execution_targets() {
    let root = xcode_fixture("swift-xcode-local-package");
    let plan = crate::tests::plan::detailed_plan(&crate::tests::PlanArgs {
        framework: Some(crate::tests::TestFramework::Swift),
        root: root.clone(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: vec![root.join("Packages/CoreKit/Sources/CoreKit/Token.swift")],
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pre-push".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: Some(false),
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: false,
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
    })
    .expect("generate plan for local SwiftPM package loaded via Xcode");
    let spm_target = plan
        .execution_targets
        .iter()
        .find(|target| target.project.as_deref() == Some("CoreKitTests"))
        .unwrap_or_else(|| panic!("missing CoreKitTests execution target: {plan:?}"));
    assert_eq!(spm_target.config.as_deref(), Some("Packages/CoreKit"));
    assert!(
        spm_target
            .runner_args
            .windows(2)
            .any(|pair| pair == ["--package-path", "Packages/CoreKit"]),
        "expected --package-path Packages/CoreKit: {spm_target:?}"
    );
}
