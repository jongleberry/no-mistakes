use super::*;
use std::collections::BTreeMap;

fn collect_swift_facts(root: &Path, all_files: &[PathBuf], packages: &[String]) -> SwiftFactMap {
    collect_swift_facts_with_sources(root, all_files, packages, None)
}

#[test]
fn collect_swift_facts_returns_empty_without_configured_packages() {
    let root = Path::new("/repo");
    assert!(collect_swift_facts(root, &[], &[]).files.is_empty());
}

#[test]
fn collect_swift_facts_returns_empty_when_packages_do_not_parse() {
    let root = Path::new("/repo");
    let files = vec![PathBuf::from("/repo/Client/Sources/App/App.swift")];
    assert!(collect_swift_facts(root, &files, &["Client".to_string()])
        .files
        .is_empty());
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
    let facts = collect_swift_facts(&root, std::slice::from_ref(&outside), &[".".to_string()]);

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
    let facts = collect_swift_facts(
        &root,
        &[manifest.clone(), source.clone()],
        &["swift-clients/core".to_string()],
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
    let facts = collect_swift_facts(
        &root,
        &[
            core.clone(),
            runner.clone(),
            custom_test.clone(),
            plugin.clone(),
        ],
        &[".".to_string()],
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
    let facts = collect_swift_facts(
        &root,
        &[v5.clone(), v6.clone(), app.clone()],
        &[".".to_string()],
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
