use crate::codebase::swift::collect_swift_facts_with_xcode;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::load_v2_config_from_visible;
use crate::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use crate::swift_api;
use std::path::PathBuf;

fn fixture_root(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn plan_args(root: &std::path::Path, changed: &str) -> crate::tests::PlanArgs {
    crate::tests::PlanArgs {
        framework: Some(crate::tests::TestFramework::Swift),
        root: root.to_path_buf(),
        config: None,
        tsconfig: None,
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: vec![root.join(changed)],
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
        include_comment: false,
        include_glob: Vec::new(),
    }
}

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
    let ambiguous = collect_swift_facts_with_xcode(
        &root,
        &all_files,
        &[],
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
        ambiguous.xcode_diagnostics.iter().any(|diag| diag
            .message
            .contains("Multiple configured `.xctestplan` files")),
        "expected ambiguity diagnostic: {:?}",
        ambiguous.xcode_diagnostics
    );
    let origin = ambiguous.packages[0].xcode.as_ref().expect("origin");
    assert!(!origin.has_test_plan);
    assert!(origin.disabled_test_targets.is_empty());

    // When exactly one configured plan references an unnamed container, apply it.
    let single = collect_swift_facts_with_xcode(
        &root,
        &all_files,
        &[],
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
    assert!(
        single.xcode_diagnostics.is_empty(),
        "{:?}",
        single.xcode_diagnostics
    );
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
    let facts = collect_swift_facts_with_xcode(
        &root,
        &all_files,
        &config.tests.swift.packages,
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
    let facts = collect_swift_facts_with_xcode(
        &root,
        &all_files,
        &config.tests.swift.packages,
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
