use super::{
    collect_xcode_packages, is_xcode_manifest_path, pbxproj, resolve, test_plan, workspace,
};
use crate::codebase::swift::collect_swift_facts_with_xcode;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{discover_files_from_visible, VisiblePathSnapshot};
use crate::config::v2::load_v2_config_from_visible;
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

#[test]
fn parses_xcode_workspace_project_and_test_plan_without_scanning_unconfigured() {
    let root = fixture_root("swift-xcode-project");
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
    let xcode_pkg = facts
        .packages
        .iter()
        .find(|pkg| pkg.xcode.is_some())
        .expect("Xcode project parsed");
    let origin = xcode_pkg.xcode.as_ref().expect("origin");
    assert!(origin.is_workspace);
    assert_eq!(origin.scheme.as_deref(), Some("Acme"));
    assert_eq!(origin.test_plan.as_deref(), Some("Acme"));
    assert!(origin.plan_enabled_test_targets.contains("AcmeAppTests"));
    assert!(origin.disabled_test_targets.contains("AcmeUITests"));

    let app_target = xcode_pkg.targets.get("AcmeApp").expect("AcmeApp target");
    assert!(!app_target.is_test);
    assert!(app_target.dependencies.iter().any(|d| d == "AcmeKit"));
    let unit_tests = xcode_pkg
        .targets
        .get("AcmeAppTests")
        .expect("AcmeAppTests target");
    assert!(unit_tests.is_test);
    assert!(unit_tests.dependencies.iter().any(|d| d == "AcmeApp"));

    assert!(
        !facts
            .packages
            .iter()
            .any(|pkg| pkg.targets.contains_key("LegacyTests")),
        "unconfigured Legacy.xcodeproj must never be scanned"
    );
}

#[test]
fn swift_api_importers_and_test_targets_work_for_xcode_workspace() {
    let root = fixture_root("swift-xcode-project");
    let report = swift_api::analyze_project(&root, None).expect("analyze xcode fixture");

    let importers = report.importers("Packages/AcmeKit/Sources/AcmeKit/Formatter.swift");
    let importer_files: Vec<&str> = importers.iter().map(|row| row.file.as_str()).collect();
    assert!(
        importer_files.contains(&"ios/Sources/AcmeApp/Router.swift"),
        "expected Router.swift in {importer_files:?}"
    );
    assert!(
        importer_files.contains(&"ios/Tests/AcmeAppTests/RouterTests.swift"),
        "expected RouterTests.swift in {importer_files:?}"
    );

    let targets = report.test_targets("Packages/AcmeKit/Sources/AcmeKit/Formatter.swift");
    assert_eq!(
        targets.len(),
        1,
        "disabled AcmeUITests must be excluded: {targets:?}"
    );
    assert_eq!(targets[0].target, "AcmeAppTests");
    assert_eq!(targets[0].package, "ios/Acme.xcworkspace");
    assert_eq!(
        targets[0].command,
        "xcodebuild test -workspace 'ios/Acme.xcworkspace' -scheme 'Acme' -testPlan 'Acme' '-only-testing:AcmeAppTests'"
    );
}

#[test]
fn broken_xcode_files_report_structured_diagnostics_instead_of_silent_skip() {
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

    let messages: Vec<String> = facts
        .xcode_diagnostics
        .iter()
        .map(|d| format!("{}: {}", d.path.display(), d.message))
        .collect();
    assert!(
        messages
            .iter()
            .any(|m| m.contains("Broken.xcodeproj/project.pbxproj") && m.contains("Malformed")),
        "missing pbxproj diagnostic: {messages:?}"
    );
    assert!(
        messages.iter().any(
            |m| m.contains("Broken.xcworkspace/contents.xcworkspacedata")
                && m.contains("Malformed")
        ),
        "missing xcworkspacedata diagnostic: {messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("Broken.xctestplan") && m.contains("Malformed")),
        "missing xctestplan diagnostic: {messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("NoScheme.xcodeproj") && m.contains("scheme")),
        "missing scheme diagnostic: {messages:?}"
    );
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
fn test_plan_emits_xcodebuild_targets_and_warnings() {
    let root = fixture_root("swift-xcode-project");
    let plan = crate::tests::plan::generate_plan(&plan_args(
        &root,
        "Packages/AcmeKit/Sources/AcmeKit/Formatter.swift",
    ))
    .expect("generate xcode test plan");

    assert_eq!(plan.selected_tests.len(), 1, "{plan:?}");
    assert_eq!(
        plan.selected_tests[0].test_file,
        "ios/Tests/AcmeAppTests/RouterTests.swift"
    );
    assert!(plan.selected_tests[0].targets[0].workspace);
    assert_eq!(plan.execution_targets.len(), 1, "{plan:?}");
    let exec = &plan.execution_targets[0];
    assert_eq!(exec.runner, "swift");
    assert_eq!(exec.config.as_deref(), Some("ios/Acme.xcworkspace"));
    assert_eq!(exec.project.as_deref(), Some("AcmeAppTests"));
    assert_eq!(exec.base_command, vec!["xcodebuild", "test"]);
    assert_eq!(
        exec.runner_args,
        vec![
            "-workspace",
            "ios/Acme.xcworkspace",
            "-scheme",
            "Acme",
            "-testPlan",
            "Acme",
            "-only-testing:AcmeAppTests/RouterTests",
        ]
    );

    let broken_root = fixture_root("swift-xcode-broken");
    let broken_plan =
        crate::tests::plan::generate_plan(&plan_args(&broken_root, "ios/SampleTests.swift"))
            .expect("generate broken xcode test plan");
    assert!(
        broken_plan
            .warnings
            .iter()
            .any(|w| w.r#type == "swift-xcode-incomplete" && w.file.contains("Broken.xcodeproj")),
        "expected swift-xcode-incomplete warning: {:?}",
        broken_plan.warnings
    );
}

#[test]
fn parsers_handle_edge_cases_and_unsupported_schemes() {
    use crate::config::v2::schema::XcodeContainerConfig;
    assert!(is_xcode_manifest_path(std::path::Path::new(
        "ios/App.xcodeproj/project.pbxproj"
    )));
    assert!(is_xcode_manifest_path(std::path::Path::new(
        "ios/App.xcworkspace/contents.xcworkspacedata"
    )));
    assert!(is_xcode_manifest_path(std::path::Path::new(
        "ios/App.xctestplan"
    )));
    assert!(!is_xcode_manifest_path(std::path::Path::new(
        "ios/App.swift"
    )));
    assert!(collect_xcode_packages(
        std::path::Path::new("/repo"),
        &[],
        &crate::config::v2::schema::XcodeConfig::default(),
        None,
    )
    .packages
    .is_empty());
    let proj = PathBuf::from("/repo/ios/App.xcodeproj");
    let pbx = proj.join("project.pbxproj");
    let mut diags = Vec::new();
    let files = vec![
        PathBuf::from("/repo/ios/Src/Main.swift"),
        PathBuf::from("/repo/ios/Sync/A.swift"),
        PathBuf::from("/repo/ios/App.xcodeproj/xcshareddata/xcschemes/Single.xcscheme"),
    ];
    let pbx_src = r#"{
        objects = {
            R = { isa = PBXProject; mainGroup = G; projectDirPath = ""; targets = (T); };
            G = { isa = PBXGroup; children = (F1, F2, F3, F4, S1); sourceTree = "<group>"; };
            F1 = { isa = PBXFileReference; path = "Src/Main.swift"; sourceTree = "SOURCE_ROOT"; };
            F2 = { isa = PBXFileReference; path = "Out.swift"; sourceTree = "BUILT_PRODUCTS_DIR"; };
            F3 = { isa = PBXFileReference; path = "Bad.swift"; sourceTree = "CUSTOM_VAR"; };
            F4 = { isa = PBXFileReference; path = "Other.xcodeproj"; sourceTree = "SOURCE_ROOT"; };
            S1 = { isa = PBXFileSystemSynchronizedRootGroup; path = "Sync"; sourceTree = "<group>"; exceptions = (E1); };
            E1 = { isa = PBXFileSystemSynchronizedBuildFileExceptionSet; target = T; membershipExceptions = ("Skip.swift"); };
            B1 = { isa = PBXBuildFile; fileRef = F1; };
            P1 = { isa = PBXSourcesBuildPhase; files = (B1); };
            PX = { isa = PBXContainerItemProxy; containerPortal = F4; remoteInfo = OtherLib; };
            D1 = { isa = PBXTargetDependency; targetProxy = PX; };
            T = { isa = PBXNativeTarget; name = App; buildPhases = (P1); dependencies = (D1); fileSystemSynchronizedGroups = (S1); productType = "com.apple.product-type.application"; };
        };
        rootObject = R;
    }"#;
    let parsed = pbxproj::parse_pbxproj_source(&proj, &pbx, pbx_src, &files, &mut diags).unwrap();
    assert_eq!(
        parsed.targets["App"].members,
        vec![PathBuf::from("/repo/ios/Src/Main.swift")]
    );
    assert_eq!(
        parsed.targets["App"].roots,
        vec![PathBuf::from("/repo/ios/Sync")]
    );
    assert_eq!(
        parsed.targets["App"].exclude,
        vec![PathBuf::from("Skip.swift")]
    );
    assert_eq!(parsed.cross_project_deps.len(), 1);
    assert!(diags.iter().any(|d| d.message.contains("CUSTOM_VAR")));

    diags.clear();
    let ws_src = r#"<Workspace version="1.0">
        <Group location="group:Sub"><FileRef location="group:A.xcodeproj"/></Group>
        <FileRef location="container:B.xcodeproj"/>
        <FileRef location="self:C.xcodeproj"/>
        <FileRef location="absolute:/tmp/Bad.xcodeproj"/>
    </Workspace>"#;
    let ws = workspace::parse_workspace_source(
        &PathBuf::from("/repo/ios/App.xcworkspace"),
        &PathBuf::from("/repo/ios/App.xcworkspace/contents.xcworkspacedata"),
        ws_src,
        &files,
        &mut diags,
    )
    .unwrap();
    assert_eq!(ws.xcode_projects.len(), 3);
    assert!(diags.iter().any(|d| d.message.contains("absolute:")));

    diags.clear();
    let plan_src =
        r#"{"testTargets":[{"target":{"containerPath":"developer:Bad.xcodeproj","name":"T1"}}]}"#;
    let plan = test_plan::parse_test_plan_source(
        &PathBuf::from("/repo/ios/P.xctestplan"),
        plan_src,
        &mut diags,
    )
    .unwrap();
    assert_eq!(plan.targets.len(), 1);
    assert!(diags.iter().any(|d| d.message.contains("developer:")));

    diags.clear();
    let scheme = resolve::resolve_scheme(
        &proj,
        &XcodeContainerConfig {
            path: "ios/App.xcodeproj".into(),
            scheme: None,
            test_plan: None,
        },
        &files,
        &mut diags,
    );
    assert_eq!(scheme.as_deref(), Some("Single"));
    assert_eq!(
        resolve::relative_path_between(&PathBuf::from("/a/b"), &PathBuf::from("/a/c")),
        "../c"
    );
}
