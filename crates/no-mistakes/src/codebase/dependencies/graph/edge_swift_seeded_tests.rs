use super::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

fn p(rel: &str) -> PathBuf {
    PathBuf::from(rel)
}

fn build_reverse_bfs_parents(
    edges: &[Edge],
    start: &Path,
) -> BTreeMap<PathBuf, (PathBuf, EdgeKind)> {
    let mut reverse: BTreeMap<PathBuf, Vec<(PathBuf, EdgeKind)>> = BTreeMap::new();
    for (from, to, kind) in edges {
        if let (Some(from_path), Some(to_path)) = (from.as_file(), to.as_file()) {
            reverse
                .entry(to_path.to_path_buf())
                .or_default()
                .push((from_path.to_path_buf(), *kind));
        }
    }
    for neighbors in reverse.values_mut() {
        neighbors.sort_by(|(a, ka), (b, kb)| a.cmp(b).then_with(|| ka.sort_key().cmp(&kb.sort_key())));
        neighbors.dedup();
    }
    let mut visited = BTreeSet::from([start.to_path_buf()]);
    let mut parents = BTreeMap::new();
    let mut queue = VecDeque::from([start.to_path_buf()]);
    while let Some(curr) = queue.pop_front() {
        if let Some(neighbors) = reverse.get(&curr) {
            for (next, kind) in neighbors {
                if visited.insert(next.clone()) {
                    parents.insert(next.clone(), (curr.clone(), *kind));
                    queue.push_back(next.clone());
                }
            }
        }
    }
    parents
}

#[test]
fn seeded_swift_edges_match_full_bfs_and_cut_fanout_on_multi_target_graph() {
    let root = p("Repo");
    let core_manifest = root.join("Core/Package.swift");
    let core_resolved = root.join("Core/Package.resolved");
    let app_manifest = root.join("App/Package.swift");
    let core_a = root.join("Core/Sources/CoreModels/A.swift");
    let core_b = root.join("Core/Sources/CoreModels/B.swift");
    let api_a = root.join("Core/Sources/CoreAPI/ApiA.swift");
    let api_b = root.join("Core/Sources/CoreAPI/ApiB.swift");
    let feature_a = root.join("App/Sources/App/AppA.swift");
    let test_a = root.join("App/Tests/AppTests/AppTests.swift");
    let helper = root.join("App/Tests/AppTests/Helper.swift");
    let unowned = root.join("Core/Generated/Extra.swift");
    let route_file = root.join("Core/Sources/CoreAPI/Routes.swift");
    let all_files = vec![
        core_manifest.clone(),
        core_resolved.clone(),
        app_manifest.clone(),
        core_a.clone(),
        core_b.clone(),
        api_a.clone(),
        api_b.clone(),
        feature_a.clone(),
        test_a.clone(),
        helper.clone(),
        unowned.clone(),
        route_file.clone(),
    ];

    let mut facts = crate::codebase::swift::SwiftFactMap::default();
    for (path, target, imports, decls, refs, helper_calls) in [
        (&core_a, Some("CoreModels"), vec![], vec!["SharedId", "ModelA"], vec![], vec![]),
        (&core_b, Some("CoreModels"), vec![], vec!["SharedId", "ModelB"], vec![], vec![]),
        (&api_a, Some("CoreAPI"), vec!["CoreModels"], vec!["SharedId", "ApiA"], vec!["SharedId", "ModelA"], vec![]),
        (&api_b, Some("CoreAPI"), vec!["CoreModels"], vec!["SharedId", "ApiB"], vec!["SharedId"], vec![]),
        (&feature_a, Some("App"), vec!["CoreAPI"], vec!["AppA"], vec!["SharedId", "ApiA"], vec![]),
        (&test_a, Some("AppTests"), vec!["App"], vec!["AppTests"], vec!["AppA"], vec!["makeFixture"]),
        (&helper, Some("AppTests"), vec![], vec!["makeFixture"], vec![], vec![]),
        (&unowned, None, vec!["CoreModels"], vec![], vec!["ModelA"], vec![]),
        (&route_file, Some("CoreAPI"), vec!["CoreModels"], vec![], vec![], vec![]),
    ] {
        let mut entry = crate::codebase::swift::SwiftFileFacts {
            path: path.clone(),
            target: target.map(str::to_string),
            imports: imports.into_iter().map(str::to_string).collect(),
            declarations: decls.iter().map(|s| (*s).to_string()).collect(),
            references: refs.into_iter().map(str::to_string).collect(),
            helper_calls: helper_calls.into_iter().map(str::to_string).collect(),
            ..Default::default()
        };
        if path == &route_file {
            entry.routes.push(crate::codebase::lang_frontends::NativeRouteFact {
                method: "GET".to_string(),
                path: "/api/a".to_string(),
                handler: "ApiA".to_string(),
                implicit_head: false,
                line: 1,
            });
        }
        for decl in &entry.declarations {
            facts.declarations.entry(decl.clone()).or_default().insert(path.clone());
        }
        if let Some(target_name) = &entry.target {
            facts.files_by_target.entry(target_name.clone()).or_default().insert(path.clone());
        }
        facts.files.insert(path.clone(), entry);
    }

    facts.packages.extend([
        crate::codebase::swift::SwiftPackageFacts {
            package_root: root.join("Core"),
            manifest_paths: vec![core_manifest.clone()],
            products: BTreeMap::from([("CoreAPI".to_string(), vec!["CoreAPI".to_string()])]),
            targets: BTreeMap::from([
                ("CoreModels".to_string(), crate::codebase::swift::SwiftTargetFacts {
                    name: "CoreModels".to_string(),
                    members: vec![core_a.clone(), core_b.clone()],
                    ..Default::default()
                }),
                ("CoreAPI".to_string(), crate::codebase::swift::SwiftTargetFacts {
                    name: "CoreAPI".to_string(),
                    dependencies: vec!["CoreModels".to_string()],
                    // Leave `members` empty to cover empty-member target fallback.
                    ..Default::default()
                }),
            ]),
            ..Default::default()
        },
        crate::codebase::swift::SwiftPackageFacts {
            package_root: root.join("App"),
            manifest_paths: vec![app_manifest.clone()],
            local_package_paths: vec!["../Core".to_string()],
            local_package_bindings: BTreeMap::from([("../Core".to_string(), "core".to_string())]),
            targets: BTreeMap::from([
                ("App".to_string(), crate::codebase::swift::SwiftTargetFacts {
                    name: "App".to_string(),
                    dependencies: vec!["CoreAPI".to_string()],
                    product_packages: BTreeMap::from([("CoreAPI".to_string(), "core".to_string())]),
                    members: vec![feature_a.clone()],
                    ..Default::default()
                }),
                ("AppTests".to_string(), crate::codebase::swift::SwiftTargetFacts {
                    name: "AppTests".to_string(),
                    is_test: true,
                    dependencies: vec!["App".to_string()],
                    members: vec![test_a.clone(), helper.clone()],
                    ..Default::default()
                }),
            ]),
            ..Default::default()
        },
    ]);

    let options = GraphConfigOptions {
        project_route_globset: compile_project_route_globset(&["Core/Sources/CoreAPI/Routes.swift".to_string()]),
        ..Default::default()
    };
    let interner = PathInterner::new();
    let mut full = Vec::new();
    collect_swift_import_edges(&facts, &mut full, &interner);
    collect_swift_reference_edges(&facts, &mut full, &interner);
    collect_swift_package_edges(&facts, &mut full, &interner);
    collect_swift_manifest_edges(&facts, &all_files, &mut full, &interner);
    collect_swift_route_edges(&root, &facts, &options, &mut full, &interner);

    for seed in [&test_a, &helper, &core_a, &api_a, &core_manifest, &core_resolved] {
        let mut seeded = Vec::new();
        collect_swift_seeded_edges(
            &root,
            &facts,
            &all_files,
            &options,
            std::slice::from_ref(seed),
            &mut seeded,
            &interner,
        );
        assert_eq!(
            build_reverse_bfs_parents(&seeded, seed),
            build_reverse_bfs_parents(&full, seed),
            "BFS tree mismatch for seed {}",
            seed.display()
        );
        assert!(
            seeded.len() < full.len(),
            "expected seeded ({}) < full ({}) for {}",
            seeded.len(),
            full.len(),
            seed.display()
        );
    }

    let mut empty = Vec::new();
    collect_swift_seeded_edges(&root, &facts, &all_files, &options, &[], &mut empty, &interner);
    assert!(empty.is_empty());
}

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
            std::slice::from_ref(seed),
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
