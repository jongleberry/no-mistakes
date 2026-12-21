use super::collect_xcode_packages;
use super::tests::{fixture_root, plan_args};
use crate::codebase::swift::collect_swift_facts_with_config;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::load_v2_config_from_visible;
use crate::swift_api;

#[test]
fn inferred_test_plan_is_used_in_execution_targets_and_discovery() {
    let root = fixture_root("swift-xcode-inferred-plan");
    let plan = crate::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Router.swift"))
        .expect("generate inferred-plan test plan");

    let selected: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(selected, vec!["ios/Tests/SmokeTests.swift"]);
    assert_eq!(plan.execution_targets.len(), 1, "{plan:?}");
    assert_eq!(
        plan.execution_targets[0].runner_args,
        vec![
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "App",
            "-testPlan",
            "Smoke",
            "-only-testing:SmokeTests/SmokeTests",
        ]
    );

    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let config = load_v2_config_from_visible(&root, None, &visible).expect("load config");
    let discovered = crate::codebase::test_discovery::discover_tests(
        &root,
        &config,
        crate::codebase::test_discovery::TestRunner::Swift,
    )
    .expect("discover tests");
    let smoke_targets = discovered
        .targets_by_path
        .get(&root.join("ios/Tests/SmokeTests.swift"))
        .expect("smoke test targets");
    assert_eq!(smoke_targets.len(), 1, "{smoke_targets:?}");
    assert_eq!(
        smoke_targets[0].runner_args,
        vec![
            "-project",
            "ios/App.xcodeproj",
            "-scheme",
            "App",
            "-testPlan",
            "Smoke",
            "-only-testing:SmokeTests",
        ]
    );
}

#[test]
fn direct_xcode_project_loads_referenced_local_swift_package() {
    let root = fixture_root("swift-xcode-local-package");
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let config = load_v2_config_from_visible(&root, None, &visible).expect("load config");
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let collected = collect_xcode_packages(&root, &all_files, &config.tests.swift.xcode, None);
    assert!(collected
        .extra_swift_packages
        .contains(&root.join("Packages/CoreKit")));
    let facts = collect_swift_facts_with_config(
        &root,
        &all_files,
        &config.tests.swift.packages,
        config.tests.swift.toolchain_version.as_deref(),
        &config.tests.swift.xcode,
        None,
    );
    assert!(
        facts.xcode_diagnostics.is_empty(),
        "{:?}",
        facts.xcode_diagnostics
    );
    assert!(facts
        .files
        .contains_key(&root.join("Packages/CoreKit/Sources/CoreKit/Token.swift")));
    assert!(facts
        .files
        .contains_key(&root.join("Packages/CoreKit/Tests/CoreKitTests/TokenTests.swift")));

    let report = swift_api::analyze_project(&root, None).expect("analyze local-package fixture");
    let targets = report.test_targets("Packages/CoreKit/Sources/CoreKit/Token.swift");
    let target_names: Vec<&str> = targets.iter().map(|t| t.target.as_str()).collect();
    assert!(target_names.contains(&"AppTests"), "{targets:?}");
    assert!(target_names.contains(&"CoreKitTests"), "{targets:?}");

    let plan = crate::tests::plan::generate_plan(&plan_args(
        &root,
        "Packages/CoreKit/Sources/CoreKit/Token.swift",
    ))
    .expect("generate plan for local Swift package edit");
    let selected: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(
        selected,
        vec![
            "Packages/CoreKit/Tests/CoreKitTests/TokenTests.swift",
            "ios/Tests/AppTests.swift",
        ]
    );
}

#[test]
fn sibling_xcode_projects_preserve_cross_project_dependencies() {
    let root = fixture_root("swift-xcode-sibling-projects");
    let report = swift_api::analyze_project(&root, None).expect("analyze sibling-projects fixture");
    let importers = report.importers("ios/CoreSources/Engine.swift");
    let importer_files: Vec<&str> = importers.iter().map(|row| row.file.as_str()).collect();
    assert!(
        importer_files.contains(&"ios/AppSources/App.swift"),
        "expected App.swift in {importer_files:?}"
    );
    assert!(
        importer_files.contains(&"ios/AppTests/AppTests.swift"),
        "expected AppTests.swift in {importer_files:?}"
    );

    let targets = report.test_targets("ios/CoreSources/Engine.swift");
    assert_eq!(targets.len(), 1, "{targets:?}");
    assert_eq!(targets[0].target, "AppTests");
    assert_eq!(targets[0].package, "ios/App.xcodeproj");

    let plan = crate::tests::plan::generate_plan(&plan_args(&root, "ios/CoreSources/Engine.swift"))
        .expect("generate plan for sibling project edit");
    let selected: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(selected, vec!["ios/AppTests/AppTests.swift"]);
}

#[test]
fn external_sync_root_files_are_analyzed_with_exclusions_preserved() {
    let root = fixture_root("swift-xcode-external-sync-root");
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let config = load_v2_config_from_visible(&root, None, &visible).expect("load config");
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let facts = collect_swift_facts_with_config(
        &root,
        &all_files,
        &config.tests.swift.packages,
        config.tests.swift.toolchain_version.as_deref(),
        &config.tests.swift.xcode,
        None,
    );

    assert!(
        facts.xcode_diagnostics.is_empty(),
        "unexpected diagnostics: {:?}",
        facts.xcode_diagnostics
    );
    let helper = root.join("Shared/Helper.swift");
    let ignored = root.join("Shared/Ignored.swift");
    assert!(facts.files.contains_key(&helper));
    assert!(!facts.files.contains_key(&ignored));
    assert!(facts.packages[0].targets["App"].members.contains(&helper));
    assert!(!facts.packages[0].targets["App"].members.contains(&ignored));

    let report =
        swift_api::analyze_project(&root, None).expect("analyze external-sync-root fixture");
    let targets = report.test_targets("Shared/Helper.swift");
    assert_eq!(targets.len(), 1, "{targets:?}");
    assert_eq!(targets[0].target, "AppTests");
    assert!(report.test_targets("Shared/Ignored.swift").is_empty());

    let helper_plan = crate::tests::plan::generate_plan(&plan_args(&root, "Shared/Helper.swift"))
        .expect("generate plan for external sync root file");
    let selected: Vec<&str> = helper_plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(selected, vec!["ios/Tests/AppTests.swift"]);

    let ignored_plan = crate::tests::plan::generate_plan(&plan_args(&root, "Shared/Ignored.swift"))
        .expect("generate plan for excluded external sync root file");
    assert!(ignored_plan.selected_tests.is_empty(), "{ignored_plan:?}");
}

#[test]
fn plan_with_only_disabled_targets_excludes_unlisted_test_targets() {
    let root = fixture_root("swift-xcode-disabled-only-plan");
    let report = swift_api::analyze_project(&root, None).expect("analyze disabled-only plan");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());
    let targets = report.test_targets("ios/Sources/Router.swift");
    assert!(
        targets.is_empty(),
        "disabled and unlisted targets must both be excluded: {targets:?}"
    );

    let plan = crate::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Router.swift"))
        .expect("generate plan for disabled-only test plan");
    assert!(
        plan.selected_tests.is_empty(),
        "no tests should be selected when the plan enables none: {:?}",
        plan.selected_tests
    );
}

#[test]
fn empty_test_plan_target_name_emits_diagnostic_and_warning() {
    let root = fixture_root("swift-xcode-empty-plan-target");
    let report = swift_api::analyze_project(&root, None).expect("analyze empty-target plan");
    assert!(
        report.warnings().iter().any(|w| {
            w.r#type == "swift-xcode-incomplete"
                && w.file.contains("BlankEntry.xctestplan")
                && w.message.contains("empty target name")
        }),
        "expected empty target name warning: {:?}",
        report.warnings()
    );
    let targets = report.test_targets("ios/Sources/Router.swift");
    assert_eq!(targets.len(), 1, "{targets:?}");
    assert_eq!(targets[0].target, "AppTests");

    let plan = crate::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Router.swift"))
        .expect("generate plan for empty-target test plan");
    assert!(
        plan.warnings.iter().any(|w| {
            w.r#type == "swift-xcode-incomplete"
                && w.file.contains("BlankEntry.xctestplan")
                && w.message.contains("empty target name")
        }),
        "expected empty target name warning in test plan: {:?}",
        plan.warnings
    );
    let selected: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(selected, vec!["ios/Tests/AppTests.swift"]);
}
