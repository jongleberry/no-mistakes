use super::*;
use std::collections::BTreeMap;

#[test]
fn collect_swift_facts_returns_empty_without_configured_packages() {
    let root = Path::new("/repo");
    assert!(
        collect_swift_facts_with_toolchain(root, &[], &[], None, None)
            .files
            .is_empty()
    );
}

#[test]
fn collect_swift_facts_returns_empty_when_packages_do_not_parse() {
    let root = Path::new("/repo");
    let files = vec![PathBuf::from("/repo/Client/Sources/App/App.swift")];
    assert!(
        collect_swift_facts_with_toolchain(root, &files, &["Client".to_string()], None, None)
            .files
            .is_empty()
    );
}

#[test]
fn target_index_prefers_the_deepest_matching_target_root() {
    let file = PathBuf::from("/repo/Client/Sources/App/Generated/Client.swift");
    let mut package = SwiftPackageFacts {
        package_root: PathBuf::from("/repo/Client"),
        ..Default::default()
    };
    package.targets = BTreeMap::from([
        (
            "App".to_string(),
            SwiftTargetFacts {
                name: "App".to_string(),
                roots: vec![PathBuf::from("/repo/Client/Sources/App")],
                ..Default::default()
            },
        ),
        (
            "Generated".to_string(),
            SwiftTargetFacts {
                name: "Generated".to_string(),
                roots: vec![PathBuf::from("/repo/Client/Sources/App/Generated")],
                ..Default::default()
            },
        ),
    ]);

    let index = target_index(&mut [package], std::slice::from_ref(&file));

    assert_eq!(
        index.get(&file).map(|(name, _)| name.as_str()),
        Some("Generated")
    );
}

#[test]
fn target_index_keeps_a_deeper_root_when_a_later_root_is_shallower() {
    let deep = PathBuf::from("/repo/Client/Sources/App/Generated/Client.swift");
    let mut package = SwiftPackageFacts {
        package_root: PathBuf::from("/repo/Client"),
        ..Default::default()
    };
    package.targets = BTreeMap::from([
        (
            "Aaa".to_string(),
            SwiftTargetFacts {
                name: "Aaa".to_string(),
                roots: vec![PathBuf::from("/repo/Client/Sources/App/Generated")],
                ..Default::default()
            },
        ),
        (
            "Zzz".to_string(),
            SwiftTargetFacts {
                name: "Zzz".to_string(),
                roots: vec![PathBuf::from("/repo/Client/Sources/App")],
                ..Default::default()
            },
        ),
    ]);

    let index = target_index(&mut [package], std::slice::from_ref(&deep));

    assert_eq!(index.get(&deep).map(|(name, _)| name.as_str()), Some("Aaa"));
}

#[test]
fn swift_files_outside_every_target_root_stay_unassigned() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-target-ownership/fixture");
    let outside = root.join("OutsideTarget.swift");
    let facts = collect_swift_facts_with_toolchain(
        &root,
        std::slice::from_ref(&outside),
        &[".".to_string()],
        None,
        None,
    );

    assert_eq!(facts.files[&outside].target, None);
    assert!(facts
        .files_by_target
        .values()
        .all(|files| !files.contains(&outside)));
}

#[test]
fn package_manifests_are_not_indexed_as_swift_source_symbols() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-native-topology/fixture");
    let manifest = root.join("swift-clients/core/Package.swift");
    let source = root.join("swift-clients/core/Sources/ExampleCore/APIClient.swift");
    let facts = collect_swift_facts_with_toolchain(
        &root,
        &[manifest.clone(), source.clone()],
        &["swift-clients/core".to_string()],
        None,
        None,
    );
    assert!(!facts.files.contains_key(&manifest));
    assert!(facts.files.contains_key(&source));
}

#[test]
fn executable_and_custom_targets_own_their_configured_source_roots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/swift-target-ownership/fixture");
    let core = root.join("Sources/Core/Core.swift");
    let runner = root.join("Tools/Runner/Runner.swift");
    let custom_test = root.join("Checks/Integration/CustomTests.swift");
    let plugin = root.join("Tooling/Plugin/Plugin.swift");
    let facts = collect_swift_facts_with_toolchain(
        &root,
        &[
            core.clone(),
            runner.clone(),
            custom_test.clone(),
            plugin.clone(),
        ],
        &[".".to_string()],
        None,
        None,
    );

    assert_eq!(facts.files[&core].target.as_deref(), Some("Core"));
    assert_eq!(facts.files[&runner].target.as_deref(), Some("Runner"));
    assert_eq!(
        facts.files[&custom_test].target.as_deref(),
        Some("CustomTests")
    );
    assert_eq!(facts.files[&plugin].target.as_deref(), Some("Plugin"));
}

#[test]
fn versioned_swift_manifests_are_excluded_from_sources_and_recorded() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-graph-gaps/fixture");
    let v5 = root.join("Package.swift");
    let v6 = root.join("Package@swift-6.0.swift");
    let app = root.join("Sources/App/App.swift");
    let facts = collect_swift_facts_with_toolchain(
        &root,
        &[v5.clone(), v6.clone(), app.clone()],
        &[".".to_string()],
        None,
        None,
    );
    assert!(!facts.files.contains_key(&v5));
    assert!(!facts.files.contains_key(&v6));
    assert!(facts.files.contains_key(&app));
    assert_eq!(facts.packages[0].manifest_paths, vec![v5, v6]);
    assert!(is_swift_manifest_file(Path::new(
        "Package@swift-5.10.swift"
    )));
    assert!(!is_swift_manifest_file(Path::new("Package@swift-.swift")));
}

#[test]
fn swift_toolchain_version_parses_valid_and_rejects_invalid_strings() {
    assert_eq!(
        SwiftToolchainVersion::parse("6").unwrap(),
        SwiftToolchainVersion {
            major: 6,
            minor: 0,
            patch: 0
        }
    );
    assert_eq!(
        SwiftToolchainVersion::parse("5.10").unwrap(),
        SwiftToolchainVersion {
            major: 5,
            minor: 10,
            patch: 0
        }
    );
    assert_eq!(
        SwiftToolchainVersion::parse("6.0.1").unwrap(),
        SwiftToolchainVersion {
            major: 6,
            minor: 0,
            patch: 1
        }
    );
    for invalid in ["", " ", "swift-6.0", "6.0.1.2", "6.a", " 6.0", "6..0"] {
        let err = SwiftToolchainVersion::parse(invalid).unwrap_err();
        assert!(
            err.contains("tests.swift.toolchainVersion"),
            "{invalid}: {err}"
        );
    }
}

#[test]
fn versioned_manifest_selection_matches_swiftpm_toolchain_precedence() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-versioned-manifests/fixture");
    let all_files = vec![
        root.join("Package.swift"),
        root.join("Package@swift-6.0.swift"),
        root.join("Package@swift-6.0.1.swift"),
        root.join("Package@swift-6.swift"),
        root.join("LocalHelper/Package.swift"),
        root.join("LocalHelper/Sources/HelperLib/Helper.swift"),
        root.join("Sources/Core/Core.swift"),
        root.join("Sources/V6Feature/V6Feature.swift"),
        root.join("Sources/PatchFeature/PatchFeature.swift"),
        root.join("Sources/MajorFeature/MajorFeature.swift"),
        root.join("Tests/CoreTests/CoreTests.swift"),
        root.join("Tests/V6FeatureTests/V6FeatureTests.swift"),
        root.join("Tests/PatchFeatureTests/PatchFeatureTests.swift"),
        root.join("Tests/MajorFeatureTests/MajorFeatureTests.swift"),
    ];
    let packages = vec![".".to_string(), "LocalHelper".to_string()];

    // Without toolchainVersion -> Package.swift
    let default_facts =
        collect_swift_facts_with_toolchain(&root, &all_files, &packages, None, None);
    let default_pkg = &default_facts.packages[0];
    assert!(default_pkg.targets.contains_key("Core"));
    assert!(default_pkg.targets.contains_key("CoreTests"));
    assert!(!default_pkg.targets.contains_key("V6Feature"));
    assert!(default_pkg.local_package_paths.is_empty());

    // 6.0 -> Package@swift-6.0.swift (includes V6Feature, V6FeatureTests, LocalHelper dep)
    let v60 = collect_swift_facts_with_toolchain(&root, &all_files, &packages, Some("6.0"), None);
    let v60_pkg = &v60.packages[0];
    assert!(v60_pkg.targets.contains_key("V6Feature"));
    assert!(v60_pkg.targets.contains_key("V6FeatureTests"));
    assert_eq!(v60_pkg.local_package_paths, vec!["LocalHelper"]);
    // Shared Swift import extractor: multiline + backticked + bare regex ignored
    assert_eq!(
        v60.files[&root.join("Sources/V6Feature/V6Feature.swift")].imports,
        vec!["Core".to_string(), "HelperLib".to_string()]
    );
    assert!(v60.files[&root.join("Sources/Core/Core.swift")]
        .imports
        .is_empty());

    // 6.0.1 -> Package@swift-6.0.1.swift
    let v601 =
        collect_swift_facts_with_toolchain(&root, &all_files, &packages, Some("6.0.1"), None);
    assert!(v601.packages[0].targets.contains_key("PatchFeature"));
    assert!(v601.packages[0].targets.contains_key("PatchFeatureTests"));

    // 6.1 -> Package@swift-6.swift (major fallback)
    let swift_six_one =
        collect_swift_facts_with_toolchain(&root, &all_files, &packages, Some("6.1"), None);
    assert!(swift_six_one.packages[0]
        .targets
        .contains_key("MajorFeature"));
    assert!(swift_six_one.packages[0]
        .targets
        .contains_key("MajorFeatureTests"));

    // 5.10 -> Package.swift fallback
    let v510 = collect_swift_facts_with_toolchain(&root, &all_files, &packages, Some("5.10"), None);
    assert!(v510.packages[0].targets.contains_key("CoreTests"));
    assert!(!v510.packages[0].targets.contains_key("V6Feature"));
}

#[test]
fn versioned_only_package_selects_matching_manifest_and_rejects_mismatch() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-versioned-manifests/versioned-only");
    let manifest = root.join("Package@swift-6.0.swift");
    let files = vec![
        manifest.clone(),
        root.join("Sources/OnlyLib/Only.swift"),
        root.join("Tests/OnlyTests/OnlyTests.swift"),
    ];
    let matched =
        collect_swift_facts_with_toolchain(&root, &files, &[".".to_string()], Some("6.0"), None);
    assert!(matched.packages[0].targets.contains_key("OnlyTests"));

    let mismatched =
        collect_swift_facts_with_toolchain(&root, &files, &[".".to_string()], Some("5.10"), None);
    assert!(mismatched.packages.is_empty());

    assert_eq!(select_primary_manifest_on_disk(&root, None), manifest);
    assert_eq!(
        select_primary_manifest_on_disk(&root, Some("6.0")),
        manifest
    );
}

#[test]
fn swift_plan_keeps_graph_and_route_facts_without_export_analysis() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/swift-graph-gaps/fixture");
    let app = root.join("Sources/App/App.swift");
    let files = [root.join("Package.swift"), app.clone()];
    let packages = [".".to_string()];
    let full = collect_swift_facts_with_toolchain(&root, &files, &packages, None, None);
    let plan = collect_projected_swift_facts_with_config(
        &root,
        &files,
        &packages,
        None,
        &XcodeConfig::default(),
        None,
        |_, _, _| {},
    );
    let full = &full.files[&app];
    let plan = &plan.files[&app];
    assert!(full.exports.decls.iter().any(|decl| decl.name == "runApp"));
    assert!(plan.exports.decls.is_empty());
    assert_eq!(plan.declarations, full.declarations);
    assert_eq!(plan.references, full.references);
    assert_eq!(plan.imports, full.imports);
    assert_eq!(plan.endpoint_paths, ["/api/v1/live"]);
}
