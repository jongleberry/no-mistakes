use super::collect_xcode_packages;
use super::tests::{fixture_root, plan_args};
use crate::codebase::swift::collect_swift_facts_with_config;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::load_v2_config_from_visible;
use crate::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use crate::swift_api;

#[test]
fn applies_only_selected_test_plan_and_reports_ambiguous_unnamed_plans() {
    let root = fixture_root("swift-xcode-multi-plan");
    let report = swift_api::analyze_project(&root, None).expect("analyze multi-plan fixture");
    let targets = report.test_targets("ios/Sources/Router.swift");
    assert_eq!(
        targets.len(),
        1,
        "only selected Fast plan's FastTests should be returned: {targets:?}"
    );
    assert_eq!(targets[0].target, "FastTests");
    assert_eq!(targets[0].package, "ios/App.xcodeproj");
    assert_eq!(
        targets[0].command,
        "xcodebuild test -project 'ios/App.xcodeproj' -scheme 'App' -testPlan 'Fast' '-only-testing:FastTests'"
    );

    let plan = crate::tests::plan::generate_plan(&plan_args(&root, "ios/Sources/Router.swift"))
        .expect("generate multi-plan test plan");
    let selected: Vec<&str> = plan
        .selected_tests
        .iter()
        .map(|entry| entry.test_file.as_str())
        .collect();
    assert_eq!(selected, vec!["ios/Tests/FastTests.swift"]);

    // Without an explicit testPlan on the container, two plans referencing the same
    // project emit a structured diagnostic and do not silently drop targets.
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let all_files = discover_files_from_visible(&root, &[], &visible);
    let ambiguous = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: None,
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/Fast.xctestplan".into(), "ios/Full.xctestplan".into()],
        },
        None,
    );
    assert!(
        ambiguous.diagnostics.iter().any(|diag| diag
            .message
            .contains("Multiple configured `.xctestplan` files")),
        "expected ambiguity diagnostic: {:?}",
        ambiguous.diagnostics
    );
    let origin = ambiguous.packages[0].xcode.as_ref().expect("origin");
    assert!(!origin.has_test_plan);
    assert!(origin.disabled_test_targets.is_empty());

    // When exactly one configured plan references an unnamed container, apply it.
    let single = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: None,
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/Fast.xctestplan".into()],
        },
        None,
    );
    assert!(single.diagnostics.is_empty(), "{:?}", single.diagnostics);
    let single_origin = single.packages[0].xcode.as_ref().expect("origin");
    assert_eq!(single_origin.test_plan.as_deref(), Some("Fast"));
    assert!(single_origin.disabled_test_targets.contains("SlowTests"));
}

#[test]
fn retains_sync_group_membership_and_scopes_exclusions_per_root() {
    let root = fixture_root("swift-xcode-sync-groups");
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

    let pkg = &facts.packages[0];
    let dual = root.join("ios/SyncA/Dual.swift");
    let excluded_a = root.join("ios/SyncA/Shared.swift");
    let included_b = root.join("ios/SyncB/Shared.swift");

    // Dual.swift is explicitly in ExplicitLib AND in SyncApp via synchronized root SyncA.
    assert!(pkg.targets["ExplicitLib"].members.contains(&dual));
    assert!(pkg.targets["SyncApp"].members.contains(&dual));

    // Shared.swift is excluded only in SyncA, so SyncB/Shared.swift remains in SyncApp.
    assert!(!pkg.targets["SyncApp"].members.contains(&excluded_a));
    assert!(pkg.targets["SyncApp"].members.contains(&included_b));

    let report = swift_api::analyze_project(&root, None).expect("analyze sync-groups fixture");
    let dual_targets = report.test_targets("ios/SyncA/Dual.swift");
    assert_eq!(dual_targets.len(), 1, "{dual_targets:?}");
    assert_eq!(dual_targets[0].target, "SyncAppTests");

    let shared_b_targets = report.test_targets("ios/SyncB/Shared.swift");
    assert_eq!(shared_b_targets.len(), 1, "{shared_b_targets:?}");
    assert_eq!(shared_b_targets[0].target, "SyncAppTests");

    let dual_plan = crate::tests::plan::generate_plan(&plan_args(&root, "ios/SyncA/Dual.swift"))
        .expect("generate plan for dual file");
    assert_eq!(dual_plan.selected_tests.len(), 1, "{dual_plan:?}");
    assert_eq!(
        dual_plan.selected_tests[0].test_file,
        "ios/Tests/SyncAppTests.swift"
    );

    let shared_b_plan =
        crate::tests::plan::generate_plan(&plan_args(&root, "ios/SyncB/Shared.swift"))
            .expect("generate plan for SyncB/Shared.swift");
    assert_eq!(shared_b_plan.selected_tests.len(), 1, "{shared_b_plan:?}");
    assert_eq!(
        shared_b_plan.selected_tests[0].test_file,
        "ios/Tests/SyncAppTests.swift"
    );
}

#[test]
fn reports_unsupported_source_tree_on_groups_and_sync_roots() {
    let root = fixture_root("swift-xcode-broken");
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
        facts.xcode_diagnostics.iter().any(|diag| {
            diag.message.contains("CUSTOM_GROUP_ROOT") && diag.message.contains("ExternalGroup")
        }),
        "missing PBXGroup unsupported sourceTree diagnostic: {:?}",
        facts.xcode_diagnostics
    );
    assert!(
        facts.xcode_diagnostics.iter().any(|diag| {
            diag.message.contains("CUSTOM_SYNC_ROOT") && diag.message.contains("SyncExternal")
        }),
        "missing synchronized root unsupported sourceTree diagnostic: {:?}",
        facts.xcode_diagnostics
    );
}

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
    assert!(facts
        .files
        .contains_key(&root.join("Packages/CoreKit/Sources/CoreKit/Token.swift")));
    assert!(facts
        .files
        .contains_key(&root.join("Packages/CoreKit/Tests/CoreKitTests/TokenTests.swift")));

    let report = swift_api::analyze_project(&root, None).expect("analyze local-package fixture");
    let targets = report.test_targets("Packages/CoreKit/Sources/CoreKit/Token.swift");
    let target_names: Vec<&str> = targets.iter().map(|t| t.target.as_str()).collect();
    assert!(
        target_names.contains(&"AppTests"),
        "expected AppTests in {targets:?}"
    );
    assert!(
        target_names.contains(&"CoreKitTests"),
        "expected CoreKitTests in {targets:?}"
    );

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
