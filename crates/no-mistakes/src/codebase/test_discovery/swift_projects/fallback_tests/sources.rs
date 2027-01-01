use super::super::coverage::PackageCoverage;
use super::super::{
    allow_fallback, swift_target_covers, SwiftFallbackDecision, SwiftFallbackScope,
};
use crate::codebase::swift::{SwiftFactMap, SwiftPackageFacts, SwiftTargetFacts};
use crate::codebase::test_discovery::filters::ProjectTestFilter;
use crate::codebase::test_discovery::{DiscoveryRequest, TestRunner};
use crate::codebase::ts_resolver::TsConfig;
use crate::config::v2::schema::NoMistakesConfig;
use crate::integration_tests::types::ConfigProject;
use no_mistakes_invocation::RepoPath;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn p(base: &Path, rel: &str) -> PathBuf {
    RepoPath::resolve_os_path(base, rel)
}

#[test]
fn guessed_non_test_target_root_stays_quiet_without_widening_scope() {
    let root = Path::new("/repo");
    let computed = p(root, "packages/computed");
    let nested = p(&computed, "Nested");
    let mut computed_pkg = SwiftPackageFacts {
        package_root: computed.clone(),
        ..Default::default()
    };
    computed_pkg.targets.insert(
        "Core".into(),
        SwiftTargetFacts {
            name: "Core".into(),
            is_test: false,
            guessed_root: true,
            roots: vec![p(&computed, "Sources/Core")],
            ..Default::default()
        },
    );
    computed_pkg.targets.insert(
        "CoreTests".into(),
        SwiftTargetFacts {
            name: "CoreTests".into(),
            is_test: true,
            roots: vec![p(&computed, "Tests/CoreTests")],
            ..Default::default()
        },
    );
    let mut nested_pkg = SwiftPackageFacts {
        package_root: nested.clone(),
        ..Default::default()
    };
    nested_pkg.targets.insert(
        "NestedTests".into(),
        SwiftTargetFacts {
            name: "NestedTests".into(),
            is_test: true,
            roots: vec![p(&nested, "Tests/NestedTests")],
            ..Default::default()
        },
    );
    let mut config = NoMistakesConfig::default();
    config.tests.swift.packages = vec![
        "packages/computed".into(),
        "packages/computed/Nested".into(),
    ];
    let mut facts = SwiftFactMap::default();
    facts.packages.push(computed_pkg);
    facts.packages.push(nested_pkg);
    let tsconfig = TsConfig::default();
    let request = DiscoveryRequest::new(root, &config, TestRunner::Swift, &[], &tsconfig)
        .with_swift_facts(Some(&facts));
    let scope = SwiftFallbackScope::for_request(&request, &[]);

    assert_eq!(
        scope.classify_path(&p(&computed, "CustomLib/Core/Tests/Helper.swift")),
        SwiftFallbackDecision::SkipConfigured
    );
    assert_eq!(
        scope.classify_path(&p(&nested, "Extra/Tests/NestedOrphan.swift")),
        SwiftFallbackDecision::SkipUnconfigured(Some(nested))
    );
    assert_eq!(
        scope.classify_path(&p(root, "apps/mobile/Tests/AppTests.swift")),
        SwiftFallbackDecision::SkipUnconfigured(None)
    );
}

#[test]
fn swift_target_covers_distinguishes_exclusions_from_root_scope() {
    let project = ConfigProject {
        runner_project_arg: Some("CoreTests".into()),
        scope: Some("Tests/CoreTests".into()),
        include: vec!["Tests/CoreTests/Included.swift".into()],
        exclude: vec!["Tests/CoreTests/Excluded.swift".into()],
        ..Default::default()
    };
    let filter = ProjectTestFilter::from_patterns(&project.include, &project.exclude).unwrap();
    assert_eq!(
        swift_target_covers(&project, &filter, "Tests/CoreTests/Excluded.swift"),
        Some(true)
    );
    assert_eq!(
        swift_target_covers(&project, &filter, "Tests/CoreTests/Orphan.swift"),
        Some(false)
    );
    assert_eq!(
        swift_target_covers(&project, &filter, "Other/File.swift"),
        None
    );

    let no_arg = ConfigProject {
        runner_project_arg: None,
        ..project
    };
    assert_eq!(
        swift_target_covers(&no_arg, &filter, "Tests/CoreTests/Excluded.swift"),
        None
    );
}

#[test]
fn allow_fallback_skips_manifests_records_target_root_orphans_and_preserves_selection() {
    let root = PathBuf::from("/repo");
    let scope = SwiftFallbackScope::Configured {
        incomplete_roots: Vec::new(),
        complete_packages: BTreeMap::from([(root.clone(), PackageCoverage::default())]),
        xcode_configured: PackageCoverage::default(),
    };
    let mut unconfigured = Vec::new();
    let manifest = p(&root, "Package.swift");
    let orphan = p(&root, "Checks/OrphanCheck.swift");
    assert!(!allow_fallback(
        Some(&scope),
        &manifest,
        "Package.swift",
        false,
        true,
        &mut unconfigured
    ));
    assert!(unconfigured.is_empty());

    assert!(!allow_fallback(
        Some(&scope),
        &orphan,
        "Checks/OrphanCheck.swift",
        false,
        true,
        &mut unconfigured
    ));
    assert_eq!(unconfigured.len(), 1);
    assert_eq!(unconfigured[0].path, orphan);
    assert_eq!(
        unconfigured[0].package_root.as_deref(),
        Some(root.as_path())
    );

    let unrestricted = SwiftFallbackScope::Unrestricted;
    assert!(!allow_fallback(
        Some(&unrestricted),
        &orphan,
        "Checks/OrphanCheck.swift",
        false,
        true,
        &mut unconfigured
    ));
}
