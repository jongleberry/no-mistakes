use super::coverage::PackageCoverage;
use super::{SwiftFallbackDecision, SwiftFallbackScope};
use crate::codebase::swift::xcode::SwiftXcodeOrigin;
use crate::codebase::swift::{SwiftFactMap, SwiftPackageFacts, SwiftTargetFacts};
use crate::codebase::test_discovery::{
    discover_from_projects_from_visible, DiscoveryRequest, TestRunner,
};
use crate::codebase::ts_resolver::TsConfig;
use crate::codebase::ts_source::VisiblePathSnapshot;
use crate::config::v2::schema::{NoMistakesConfig, XcodeContainerConfig};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn complete_pkg(root: &Path, target_name: &str, is_test: bool) -> (PathBuf, PackageCoverage) {
    let mut coverage = PackageCoverage::default();
    let target_root = root
        .join(if is_test { "Tests" } else { "Sources" })
        .join(target_name);
    coverage.covered_roots.push(target_root);
    (root.to_path_buf(), coverage)
}

#[test]
fn unrestricted_scope_includes_any_path() {
    let scope = SwiftFallbackScope::Unrestricted;
    assert_eq!(
        scope.classify_path(Path::new("/repo/apps/mobile/Tests/AppTests.swift")),
        SwiftFallbackDecision::Include
    );
}

#[test]
fn empty_incomplete_roots_distinguish_configured_and_unconfigured_paths() {
    let scope = SwiftFallbackScope::Configured {
        incomplete_roots: Vec::new(),
        complete_packages: BTreeMap::from([complete_pkg(
            Path::new("/repo/packages/core"),
            "CoreTests",
            true,
        )]),
        xcode_configured: PackageCoverage::default(),
    };
    assert_eq!(
        scope.classify_path(Path::new(
            "/repo/packages/core/Tests/CoreTests/WidgetTests.swift"
        )),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(Path::new("/repo/packages/core/Extra/Tests/Orphan.swift")),
        SwiftFallbackDecision::SkipUnconfigured(Some(PathBuf::from("/repo/packages/core")))
    );
    assert_eq!(
        scope.classify_path(Path::new("/repo/apps/mobile/Tests/AppTests.swift")),
        SwiftFallbackDecision::SkipUnconfigured(None)
    );
}

#[test]
fn root_complete_package_covers_targets_and_excludes_but_warns_on_unowned_apps() {
    let root = Path::new("/repo");
    let mut pkg = SwiftPackageFacts {
        package_root: root.to_path_buf(),
        ..Default::default()
    };
    pkg.targets.insert(
        "Core".into(),
        SwiftTargetFacts {
            name: "Core".into(),
            is_test: false,
            roots: vec![root.join("Sources/Core")],
            exclude: vec![PathBuf::from("Fixtures")],
            ..Default::default()
        },
    );
    pkg.targets.insert(
        "CoreTests".into(),
        SwiftTargetFacts {
            name: "CoreTests".into(),
            is_test: true,
            roots: vec![root.join("Tests/CoreTests")],
            exclude: vec![PathBuf::from("Excluded")],
            root_excludes: BTreeMap::from([(
                root.join("Tests/CoreTests"),
                vec![PathBuf::from("RootExcluded")],
            )]),
            members: vec![root.join("Tests/CoreTests/WidgetTests.swift")],
            ..Default::default()
        },
    );
    pkg.targets.insert(
        "Explicit".into(),
        SwiftTargetFacts {
            name: "Explicit".into(),
            is_test: false,
            roots: vec![root.join("Custom")],
            sources: Some(vec![PathBuf::from("Included")]),
            ..Default::default()
        },
    );
    let mut config = NoMistakesConfig::default();
    config.tests.swift.packages = vec![".".into()];
    let mut facts = SwiftFactMap::default();
    facts.packages.push(pkg);
    let tsconfig = TsConfig::default();
    let request = DiscoveryRequest::new(root, &config, TestRunner::Swift, &[], &tsconfig)
        .with_swift_facts(Some(&facts));
    let scope = SwiftFallbackScope::for_request(&request, &[]);

    assert_eq!(
        scope.classify_path(&root.join("Tests/CoreTests/WidgetTests.swift")),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(&root.join("Sources/Core/Tests/Helper.swift")),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(&root.join("Sources/Core/Fixtures/Tests/FixtureTests.swift")),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(&root.join("Tests/CoreTests/Excluded/Tests/ExcludedTests.swift")),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(&root.join("Tests/CoreTests/RootExcluded/Tests/Skip.swift")),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(&root.join("Custom/Included/Tests/Support.swift")),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(&root.join("Custom/Unlisted/Tests/OrphanTests.swift")),
        SwiftFallbackDecision::SkipUnconfigured(Some(root.to_path_buf()))
    );
    assert_eq!(
        scope.classify_path(&root.join("apps/mobile/Tests/AppTests.swift")),
        SwiftFallbackDecision::SkipUnconfigured(Some(root.to_path_buf()))
    );
}

#[test]
fn nested_complete_package_owns_its_files_inside_complete_or_incomplete_parent() {
    let parent = PathBuf::from("/repo/packages/dynamic");
    let nested = PathBuf::from("/repo/packages/dynamic/Nested");
    let scope = SwiftFallbackScope::Configured {
        incomplete_roots: vec![parent.clone()],
        complete_packages: BTreeMap::from([complete_pkg(&nested, "NestedTests", true)]),
        xcode_configured: PackageCoverage::default(),
    };
    assert_eq!(
        scope.classify_path(Path::new(
            "/repo/packages/dynamic/Extra/Tests/DynTests.swift"
        )),
        SwiftFallbackDecision::Include
    );
    assert_eq!(
        scope.classify_path(Path::new(
            "/repo/packages/dynamic/Nested/Tests/NestedTests/Ok.swift"
        )),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(Path::new(
            "/repo/packages/dynamic/Nested/Extra/Tests/NestedTests.swift"
        )),
        SwiftFallbackDecision::SkipUnconfigured(Some(nested.clone()))
    );
    assert_eq!(
        scope.classify_path(Path::new("/repo/apps/mobile/Tests/AppTests.swift")),
        SwiftFallbackDecision::SkipUnconfigured(None)
    );

    let mut parent_cov = PackageCoverage::default();
    parent_cov.excluded_paths.push(nested.clone());
    let both_complete = SwiftFallbackScope::Configured {
        incomplete_roots: Vec::new(),
        complete_packages: BTreeMap::from([
            (parent, parent_cov),
            complete_pkg(&nested, "NestedTests", true),
        ]),
        xcode_configured: PackageCoverage::default(),
    };
    assert_eq!(
        both_complete.classify_path(Path::new(
            "/repo/packages/dynamic/Nested/Extra/Tests/NestedTests.swift"
        )),
        SwiftFallbackDecision::SkipUnconfigured(Some(nested))
    );
}

#[test]
fn complete_xcode_parent_folder_reports_sibling_tests_unconfigured() {
    let root = Path::new("/repo");
    let mut config = NoMistakesConfig::default();
    config.tests.swift.packages = vec![".".into()];
    config
        .tests
        .swift
        .xcode
        .projects
        .push(XcodeContainerConfig {
            path: "ios/App.xcodeproj".into(),
            scheme: Some("App".into()),
            test_plan: None,
        });
    let mut facts = SwiftFactMap::default();
    facts.packages.push(SwiftPackageFacts {
        package_root: root.to_path_buf(),
        ..Default::default()
    });
    let mut xcode_pkg = SwiftPackageFacts {
        package_root: root.join("ios"),
        manifest_paths: vec![root.join("ios/App.xcodeproj/project.pbxproj")],
        xcode: Some(SwiftXcodeOrigin {
            project_path: root.join("ios/App.xcodeproj"),
            bindings: Vec::new(),
            has_unresolved_members: false,
        }),
        ..Default::default()
    };
    xcode_pkg.targets.insert(
        "App".into(),
        SwiftTargetFacts {
            name: "App".into(),
            is_test: false,
            members: vec![root.join("ios/Tests/Helper.swift")],
            ..Default::default()
        },
    );
    facts.packages.push(xcode_pkg);
    let tsconfig = TsConfig::default();
    let request = DiscoveryRequest::new(root, &config, TestRunner::Swift, &[], &tsconfig)
        .with_swift_facts(Some(&facts));
    let scope = SwiftFallbackScope::for_request(&request, &[]);
    assert_eq!(
        scope.classify_path(&root.join("ios/Tests/Helper.swift")),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(&root.join("ios/Tests/OtherTests.swift")),
        SwiftFallbackDecision::SkipUnconfigured(Some(root.to_path_buf()))
    );

    facts.packages[1]
        .xcode
        .as_mut()
        .unwrap()
        .has_unresolved_members = true;
    let incomplete_request =
        DiscoveryRequest::new(root, &config, TestRunner::Swift, &[], &tsconfig)
            .with_swift_facts(Some(&facts));
    let incomplete_scope = SwiftFallbackScope::for_request(&incomplete_request, &[]);
    assert_eq!(
        incomplete_scope.classify_path(&root.join("ios/Tests/OtherTests.swift")),
        SwiftFallbackDecision::Include
    );
}

#[test]
fn missing_swift_facts_keeps_filename_fallback_active() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-configured-fallback");
    let mut config = NoMistakesConfig::default();
    config.tests.swift.packages = vec!["packages/core".to_string()];
    let snapshot = VisiblePathSnapshot::new(&root);
    let visible = snapshot.paths_for(&root);
    let tsconfig = TsConfig::default();
    let request = DiscoveryRequest::new(&root, &config, TestRunner::Swift, &visible, &tsconfig);
    assert_eq!(
        SwiftFallbackScope::for_request(&request, &[]),
        SwiftFallbackScope::Unrestricted
    );

    let discovered = discover_from_projects_from_visible(request, Vec::new(), None).unwrap();
    assert!(discovered.used_fallback);
    assert!(discovered
        .tests
        .iter()
        .any(|path| path.ends_with("apps/mobile/Tests/MobileAppTests.swift")));
    assert!(discovered.unconfigured_swift_tests.is_empty());
}
