use super::coverage::PackageCoverage;
use super::{SwiftFallbackDecision, SwiftFallbackScope};
use crate::codebase::swift::{SwiftFactMap, SwiftPackageFacts, SwiftTargetFacts};
use crate::codebase::test_discovery::{DiscoveryRequest, TestRunner};
use crate::codebase::ts_resolver::TsConfig;
use crate::config::v2::schema::NoMistakesConfig;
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
