use super::{fixture_root, plan_args};
use no_mistakes_core::codebase::swift::xcode::collect_xcode_packages;
use no_mistakes_core::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use no_mistakes_core::config::v2::schema::{XcodeConfig, XcodeContainerConfig};
use no_mistakes_core::swift_api;

#[test]
fn malformed_and_unreadable_shared_schemes_report_swift_xcode_incomplete() {
    let root = fixture_root("swift-xcode-malformed-scheme");
    let report = swift_api::analyze_project(&root, None).expect("analyze malformed scheme fixture");
    assert!(
        report.warnings().iter().any(|w| {
            w.r#type == "swift-xcode-incomplete"
                && w.file == "ios/App.xcodeproj/xcshareddata/xcschemes/App.xcscheme"
                && w.message.contains("Malformed shared scheme")
        }),
        "expected malformed scheme warning: {:?}",
        report.warnings()
    );
    // Tests remain selected even when the scheme XML is malformed.
    assert_eq!(report.test_targets("ios/Sources/Engine.swift").len(), 1);

    let plan =
        no_mistakes_core::tests::plan::detailed_plan(&plan_args(&root, "ios/Sources/Engine.swift"))
            .expect("generate plan for malformed scheme");
    assert_eq!(plan.selected_tests.len(), 1);
    assert!(plan.warnings.iter().any(|w| {
        w.r#type == "swift-xcode-incomplete"
            && w.file == "ios/App.xcodeproj/xcshareddata/xcschemes/App.xcscheme"
    }));

    // Unreadable scheme path (present in file list, cannot be read) also warns and keeps tests selected.
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let mut all_files = discover_files_from_visible(&root, &[], &visible);
    let missing_scheme = root.join("ios/App.xcodeproj/xcshareddata/xcschemes/Unreadable.xcscheme");
    all_files.push(missing_scheme.clone());
    let unreadable = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("Unreadable".into()),
                test_plan: None,
            }],
            workspaces: Vec::new(),
            test_plans: Vec::new(),
        },
        None,
    );
    assert!(
        unreadable.diagnostics.iter().any(|d| {
            d.path == missing_scheme && d.message.contains("Cannot read shared scheme `Unreadable`")
        }),
        "expected unreadable scheme diagnostic: {:?}",
        unreadable.diagnostics
    );

    // Malformed shared scheme is still reported even when a test plan is explicitly bound.
    let with_plan = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/App.xcodeproj".into(),
                scheme: Some("App".into()),
                test_plan: Some("ios/App.xctestplan".into()),
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/App.xctestplan".into()],
        },
        None,
    );
    assert!(
        with_plan
            .diagnostics
            .iter()
            .any(|d| d.message.contains("Malformed shared scheme `App`")),
        "expected malformed scheme warning even with bound plan: {:?}",
        with_plan.diagnostics
    );

    // Clean twin: valid shared scheme with a bound plan produces no warnings.
    let clean = collect_xcode_packages(
        &root,
        &all_files,
        &XcodeConfig {
            projects: vec![XcodeContainerConfig {
                path: "ios/Clean.xcodeproj".into(),
                scheme: Some("Clean".into()),
                test_plan: Some("ios/Clean.xctestplan".into()),
            }],
            workspaces: Vec::new(),
            test_plans: vec!["ios/Clean.xctestplan".into()],
        },
        None,
    );
    assert!(clean.diagnostics.is_empty(), "{:?}", clean.diagnostics);
}
