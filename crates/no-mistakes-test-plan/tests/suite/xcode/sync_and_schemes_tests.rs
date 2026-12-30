use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::{collect_xcode_packages, pbxproj, resolve};
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use no_mistakes_core::swift_api;
use std::path::PathBuf;

#[test]
fn unowned_sync_exceptions_phase_exceptions_and_variant_groups_assign_target_members() {
    let root = fixture_root("swift-xcode-sync-unowned-exception");
    let report = swift_api::analyze_project(&root, None).expect("analyze sync-unowned fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());

    let helper_targets: Vec<String> = report
        .test_targets("ios/UnitTests/Helper.swift")
        .into_iter()
        .map(|t| t.target)
        .collect();
    assert_eq!(helper_targets, vec!["UITests", "UnitTests"]);

    let phase_targets: Vec<String> = report
        .test_targets("ios/UnitTests/PhaseShared.swift")
        .into_iter()
        .map(|t| t.target)
        .collect();
    assert_eq!(phase_targets, vec!["UITests", "UnitTests"]);

    assert!(report
        .test_targets("ios/UnitTests/Excluded.swift")
        .is_empty());

    let localized_targets: Vec<String> = report
        .test_targets("ios/Sources/Localized.swift")
        .into_iter()
        .map(|t| t.target)
        .collect();
    assert!(
        localized_targets.contains(&"UITests".to_string()),
        "{localized_targets:?}"
    );

    let helper_plan = no_mistakes_core::tests::plan::generate_plan(&plan_args(
        &root,
        "ios/UnitTests/Helper.swift",
    ))
    .expect("generate plan for shared sync helper");
    let planned_targets: Vec<&str> = helper_plan
        .execution_targets
        .iter()
        .filter_map(|t| t.project.as_deref())
        .collect();
    assert!(
        planned_targets.contains(&"UnitTests"),
        "{planned_targets:?}"
    );
    assert!(planned_targets.contains(&"UITests"), "{planned_targets:?}");

    let mut diags = Vec::new();
    let proj = PathBuf::from("/repo/ios/Proxy.xcodeproj");
    let proxy_src = r#"{
        objects = {
            R = { isa = PBXProject; mainGroup = G; targets = (T); };
            G = { isa = PBXGroup; children = (); sourceTree = "<group>"; };
            RP = { isa = PBXReferenceProxy; path = Remote.swift; };
            BF = { isa = PBXBuildFile; fileRef = RP; };
            P = { isa = PBXSourcesBuildPhase; files = (BF); };
            T = { isa = PBXNativeTarget; name = App; buildPhases = (P); productType = "com.apple.product-type.application"; };
        };
        rootObject = R;
    }"#;
    let parsed = pbxproj::parse_pbxproj_source(
        &proj,
        &proj.join("project.pbxproj"),
        proxy_src,
        &[],
        &mut diags,
    );
    assert!(parsed.is_some());
    assert!(
        diags
            .iter()
            .any(|d| d.message.contains("PBXReferenceProxy") && d.message.contains("Remote.swift")),
        "expected PBXReferenceProxy diagnostic: {diags:?}"
    );
}

#[test]
fn workspace_resolves_member_project_shared_scheme_and_diagnoses_edge_cases() {
    let root = fixture_root("swift-xcode-workspace-member-scheme");
    let report = swift_api::analyze_project(&root, None).expect("analyze member-scheme fixture");
    assert!(report.warnings().is_empty(), "{:?}", report.warnings());
    let targets = report.test_targets("ios/Sources/Engine.swift");
    assert_eq!(targets.len(), 1, "{targets:?}");
    assert_eq!(
        targets[0].command,
        "xcodebuild test -workspace 'ios/Suite.xcworkspace' -scheme 'AppShared' '-only-testing:EngineTests'"
    );

    let plan =
        no_mistakes_core::tests::plan::detailed_plan(&plan_args(&root, "ios/Sources/Engine.swift"))
            .expect("generate plan for workspace member scheme");
    assert!(plan.warnings.is_empty(), "{:?}", plan.warnings);
    assert_eq!(
        plan.execution_targets[0].runner_args,
        vec![
            "-workspace",
            "ios/Suite.xcworkspace",
            "-scheme",
            "AppShared",
            "-only-testing:EngineTests/EngineTests",
        ]
    );

    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let mut all_files = discover_files_from_visible(&root, &[], &visible);
    all_files.push(root.join("ios/Suite.xcworkspace/xcshareddata/xcschemes/Extra.xcscheme"));
    let multi = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: Vec::new(),
            workspaces: vec![XcodeContainerConfig {
                path: "ios/Suite.xcworkspace".into(),
                scheme: None,
                test_plan: None,
            }],
            test_plans: Vec::new(),
        },
        None,
    );
    assert!(
        multi
            .diagnostics
            .iter()
            .any(|d| d.message.contains("Multiple shared schemes")
                && d.message.contains("AppShared")),
        "expected multiple shared schemes diagnostic: {:?}",
        multi.diagnostics
    );

    let mut diags = Vec::new();
    let ws = PathBuf::from("/repo/ios/Suite.xcworkspace");
    let user_scheme_files = vec![ws.join("xcuserdata/dev.xcuserdatad/xcschemes/Private.xcscheme")];
    assert!(resolve::resolve_scheme(
        &ws,
        &[],
        &XcodeContainerConfig {
            path: "ios/Suite.xcworkspace".into(),
            scheme: None,
            test_plan: None,
        },
        &user_scheme_files,
        &mut diags,
    )
    .is_none());
    assert!(
        diags.iter().any(|d| d.message.contains("xcuserdata")),
        "expected xcuserdata scheme diagnostic: {diags:?}"
    );
}
