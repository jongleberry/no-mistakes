use super::edge_swift_collect_imports_tests::collect_swift_import_edges;
use super::edge_swift_seeded_tests::{build_reverse_bfs_parents, p};
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn seeded_swift_edges_preserve_xcode_multi_owner_and_visibility_boundaries() {
    let root = p("Workspace");
    let shared = root.join("Shared/Shared.swift");
    let consumer = root.join("App/App.swift");
    let sibling_test = root.join("App/AppTests.swift");
    let manifest = root.join("App.xcodeproj/project.pbxproj");
    let all_files = vec![shared.clone(), consumer.clone(), sibling_test.clone(), manifest.clone()];

    let mut facts = crate::codebase::swift::SwiftFactMap::default();
    facts.files.insert(shared.clone(), crate::codebase::swift::SwiftFileFacts {
        path: shared.clone(),
        target: Some("SharedLib".to_string()),
        declarations: vec!["SharedType".to_string()],
        ..Default::default()
    });
    facts.files.insert(consumer.clone(), crate::codebase::swift::SwiftFileFacts {
        path: consumer.clone(),
        target: Some("App".to_string()),
        imports: vec!["SharedLib".to_string()],
        references: vec!["SharedType".to_string(), "TestOnly".to_string()],
        ..Default::default()
    });
    facts.files.insert(sibling_test.clone(), crate::codebase::swift::SwiftFileFacts {
        path: sibling_test.clone(),
        target: Some("AppTests".to_string()),
        declarations: vec!["TestOnly".to_string()],
        ..Default::default()
    });
    facts.declarations.insert("SharedType".to_string(), BTreeSet::from([shared.clone()]));
    facts.declarations.insert("TestOnly".to_string(), BTreeSet::from([sibling_test.clone()]));
    facts.files_by_target.insert("SharedLib".to_string(), BTreeSet::from([shared.clone()]));
    facts.packages.push(crate::codebase::swift::SwiftPackageFacts {
        package_root: root.clone(),
        manifest_paths: vec![manifest.clone()],
        xcode: Some(crate::codebase::swift::xcode::SwiftXcodeOrigin {
            project_path: root.join("App.xcodeproj"),
            bindings: Vec::new(),
            has_unresolved_members: false,
        }),
        targets: BTreeMap::from([
            ("SharedLib".to_string(), crate::codebase::swift::SwiftTargetFacts {
                name: "SharedLib".to_string(),
                members: vec![shared.clone()],
                ..Default::default()
            }),
            ("App".to_string(), crate::codebase::swift::SwiftTargetFacts {
                name: "App".to_string(),
                dependencies: vec!["SharedLib".to_string()],
                members: vec![consumer.clone(), shared.clone()],
                ..Default::default()
            }),
            ("AppTests".to_string(), crate::codebase::swift::SwiftTargetFacts {
                name: "AppTests".to_string(),
                is_test: true,
                dependencies: vec!["App".to_string()],
                members: vec![sibling_test.clone()],
                ..Default::default()
            }),
        ]),
        ..Default::default()
    });

    let options = GraphConfigOptions::default();
    let interner = PathInterner::new();
    let mut full = Vec::new();
    collect_swift_import_edges(&facts, &mut full, &interner);
    collect_swift_reference_edges(&facts, &mut full, &interner);
    collect_swift_package_edges(&facts, &mut full, &interner);
    collect_swift_manifest_edges(&facts, &all_files, &mut full, &interner);

    for seed in [&shared, &sibling_test, &manifest] {
        let mut seeded = Vec::new();
        collect_swift_seeded_edges(
            &root,
            &facts,
            &all_files,
            &options,
            &SwiftReverseSeeds { inputs: vec![seed.clone()], expansion: Vec::new() },
            None,
            &mut seeded,
            &interner,
        );
        assert_eq!(
            build_reverse_bfs_parents(&seeded, seed),
            build_reverse_bfs_parents(&full, seed),
            "Xcode BFS mismatch for {}",
            seed.display()
        );
    }
}
