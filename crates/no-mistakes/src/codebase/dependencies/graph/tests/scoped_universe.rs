#[test]
fn scoped_dependency_traversal_rejects_file_bridges_before_expansion() {
    let source = n("/repo/source.ts");
    let bridge = n("/repo/ignored/bridge.ts");
    let target = n("/repo/target.ts");
    let symbol = NodeId::symbol(p("/repo/owner.ts"), "owned");
    let queue = NodeId::queue_job(p("/repo/queue.ts"), "work");
    let module = NodeId::module("external");
    let mut forward = EdgeMap::default();
    forward.insert(
        source.clone(),
        vec![
            (bridge.clone(), EdgeKind::Import),
            (module.clone(), EdgeKind::Import),
            (symbol.clone(), EdgeKind::Import),
            (queue.clone(), EdgeKind::QueueEnqueue),
        ],
    );
    forward.insert(bridge, vec![(target.clone(), EdgeKind::Import)]);
    let graph = from_typed_maps(p("/repo"), forward, EdgeMap::default());
    let universe = [
        p("/repo/source.ts"),
        p("/repo/target.ts"),
        p("/repo/owner.ts"),
        p("/repo/queue.ts"),
    ]
    .into_iter()
    .collect();

    let entries = graph.deps_of_in_file_universe(&[source], None, None, &universe);
    let nodes = entries
        .into_iter()
        .map(|entry| entry.node)
        .collect::<HashSet<_>>();

    assert_eq!(nodes, HashSet::from([module, symbol, queue]));
    assert!(!nodes.contains(&target));
    assert!(graph
        .deps_of_in_file_universe(&[n("/repo/ignored/root.ts")], None, None, &universe)
        .is_empty());
}

#[test]
fn excluded_file_cuts_only_paths_through_that_file() {
    let test = n("/repo/test.ts");
    let mocked = n("/repo/mocked.ts");
    let shared = n("/repo/shared.ts");
    let leaf = n("/repo/leaf.ts");
    let mut forward = EdgeMap::default();
    forward.insert(test.clone(), vec![(mocked.clone(), EdgeKind::Import)]);
    forward.insert(mocked, vec![(shared.clone(), EdgeKind::Import)]);
    forward.insert(shared.clone(), vec![(leaf.clone(), EdgeKind::DynamicImport)]);
    let graph = from_typed_maps(p("/repo"), forward, EdgeMap::default());
    let universe = [
        p("/repo/test.ts"),
        p("/repo/mocked.ts"),
        p("/repo/shared.ts"),
        p("/repo/leaf.ts"),
    ]
    .into_iter()
    .collect();
    let excluded = HashSet::from([p("/repo/mocked.ts")]);
    let allowed = HashSet::from([EdgeKind::Import, EdgeKind::DynamicImport]);
    assert!(graph
        .test_runtime_deps(None, std::slice::from_ref(&test), &allowed, Some(&universe), Some(&excluded))
        .is_empty());

    // The shared descendant remains reachable by an independent import.
    let mut forward = EdgeMap::default();
    forward.insert(
        test.clone(),
        vec![
            (n("/repo/mocked.ts"), EdgeKind::Import),
            (shared.clone(), EdgeKind::Import),
        ],
    );
    forward.insert(n("/repo/mocked.ts"), vec![(shared.clone(), EdgeKind::Import)]);
    forward.insert(shared.clone(), vec![(leaf.clone(), EdgeKind::DynamicImport)]);
    let graph = from_typed_maps(p("/repo"), forward, EdgeMap::default());
    let nodes = graph
        .test_runtime_deps(None, &[test], &allowed, Some(&universe), Some(&excluded))
        .into_iter()
        .map(|entry| entry.node)
        .collect::<HashSet<_>>();
    assert_eq!(nodes, HashSet::from([shared, leaf]));
}

#[test]
fn test_runtime_overlay_indexes_both_directions_and_respects_mocks() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase-analysis/thistle-runtime")
        .canonicalize()
        .unwrap();
    let config = crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = DepGraph::build_with_plan(&root, &config, GraphBuildPlan::imports_and_workspace()).unwrap();
    let test = NodeId::file(root.join("meadow.test.ts"));
    let entry = NodeId::file(root.join("packages/sprig/index.js"));
    let runtime = graph.test_runtime_edges(None);
    assert!(runtime.forward_neighbors(&test).unwrap().iter().any(|(to, _)| to == &entry));
    assert!(runtime.reverse_neighbors(&entry).unwrap().iter().any(|(from, _)| from == &test));
    assert!(!graph.dependencies_of_node(&test).unwrap().iter().any(|(to, _)| to == &entry));
    let excluded = HashSet::from([root.join("packages/sprig/src/index.ts")]);
    let allowed = HashSet::from([EdgeKind::Import, EdgeKind::WorkspaceImport]);
    assert!(graph.test_runtime_deps(None, std::slice::from_ref(&test), &allowed, None, Some(&excluded))
        .iter().any(|row| row.node == entry));
    let excluded = HashSet::from([root.join("packages/sprig/index.js")]);
    assert!(!graph.test_runtime_deps(None, &[test], &allowed, None, Some(&excluded))
        .iter().any(|row| row.node == entry));
}

#[test]
fn workspace_main_field_keeps_runner_entries_on_runtime_projection() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/workspace-main-field/fixture/bundler")
        .canonicalize()
        .unwrap();
    let config = crate::codebase::ts_resolver::resolve_tsconfig(None, &root).unwrap();
    let graph = DepGraph::build_with_plan(&root, &config, GraphBuildPlan::imports_and_workspace())
        .unwrap();
    let overlay = graph.test_runtime_overlay();

    let typescript_entry = root.join("packages/both/index.js");
    let runtime_entry = root.join("packages/both/other.js");
    assert_eq!(
        overlay
            .entries_for(&typescript_entry, "both")
            .collect::<Vec<_>>(),
        vec![runtime_entry.as_path()]
    );

    let module_entry = root.join("packages/module-only/other.js");
    let importer = NodeId::file(root.join("main.ts"));
    let runtime = graph.test_runtime_edges(None);
    assert!(
        runtime
            .forward_neighbors(&importer)
            .unwrap()
            .iter()
            .any(|(target, kind)| *target == NodeId::file(&module_entry)
                && *kind == EdgeKind::Import),
        "module-only runtime entry missing from {:?}",
        runtime.forward_neighbors(&importer)
    );
}
