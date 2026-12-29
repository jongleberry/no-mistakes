use super::*;

#[test]
fn external_star_exports_follow_public_maps_without_hiding_uncertain_selectors() {
    let (dir, graph) = graph("external-star-exports");
    let consumer = NodeId::file(dir.path().join("src/consumer.mts"));
    let unknown: Vec<_> = graph
        .dependencies_of_node(&consumer)
        .into_iter()
        .flatten()
        .filter(|(_, kind)| **kind == EdgeKind::SymbolImportUnknown)
        .collect();
    assert!(
        unknown.is_empty(),
        "public map exports must resolve: {unknown:#?}"
    );
    for barrel in ["adapter", "typed", "nested"] {
        let symbol = NodeId::symbol(dir.path().join(format!("src/{barrel}.mts")), "Queue");
        assert!(graph
            .dependencies_of_node(&consumer)
            .into_iter()
            .flatten()
            .any(|(target, kind)| *target == symbol && *kind == EdgeKind::SymbolImport));
    }
    let controls = NodeId::file(dir.path().join("src/controls.mts"));
    let unknown: Vec<_> = graph
        .dependencies_of_node(&controls)
        .into_iter()
        .flatten()
        .filter(|(_, kind)| **kind == EdgeKind::SymbolImportUnknown)
        .collect();
    for suffix in [
        "blocked.mts#Queue",
        "missing.mts#Queue",
        "mixed.mts#Queue",
        "adapter.mts#default",
        "adapter.mts#absent",
        "no-map.mts#Queue",
        "unresolved-member.mts#Queue",
    ] {
        assert!(
            unknown.iter().any(
                |(target, _)| matches!(target, NodeId::Module(name) if name.ends_with(suffix))
            ),
            "uncertain selector {suffix} must remain advisory: {unknown:#?}"
        );
    }
}

fn graph(name: &str) -> (tempfile::TempDir, DepGraph) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../test-cases/codebase-analysis/{name}/fixture"));
    let dir = crate::test_support::materialize_saved_fixture(&source);
    crate::test_support::git_init(dir.path());
    crate::test_support::git_add_all(dir.path());
    let config = TsConfig {
        dir: dir.path().to_path_buf(),
        paths: vec![("@blocked/*".to_owned(), vec!["./missing/*".to_owned()])],
        paths_dir: dir.path().to_path_buf(),
        base_url: Some(dir.path().to_path_buf()),
    };
    let graph = DepGraph::build_with_plan(
        dir.path(),
        &config,
        GraphBuildPlan {
            symbols: true,
            symbol_import_selectors: true,
            ..Default::default()
        },
    )
    .unwrap();
    (dir, graph)
}

#[test]
fn external_star_projection_keeps_cycles_conditions_and_collisions_unknown() {
    let (dir, graph) = graph("external-star-exports-controls");
    let consumer = NodeId::file(dir.path().join("src/consumer.mts"));
    let edges = graph.dependencies_of_node(&consumer).unwrap();
    for barrel in [
        "cycle-a",
        "conditional",
        "relay",
        "distinct",
        "malformed",
        "missing-target",
        "known-ambiguous",
        "escaped-adapter",
        "named-missing",
        "named-namespace",
        "named-cycle",
        "named-type",
        "single-collision",
        "nested-collision",
    ] {
        let suffix = format!("{barrel}.mts#Queue");
        assert!(
            edges
                .iter()
                .any(|(target, kind)| *kind == EdgeKind::SymbolImportUnknown
                    && matches!(target, NodeId::Module(name) if name.ends_with(&suffix))),
            "{barrel}: {edges:#?}"
        );
    }
    for (barrel, kind) in [
        ("alias", EdgeKind::SymbolImport),
        ("baseurl-owned", EdgeKind::SymbolImport),
        ("override", EdgeKind::SymbolImport),
        ("same", EdgeKind::SymbolImport),
        ("runtime-nested", EdgeKind::SymbolImport),
        ("runtime-named", EdgeKind::SymbolImport),
        ("typed-named", EdgeKind::SymbolImport),
        ("types", EdgeKind::SymbolTypeImport),
        ("workspace-type-star", EdgeKind::SymbolTypeImport),
        ("mixed-namespace", EdgeKind::SymbolImport),
        ("mixed-namespace", EdgeKind::SymbolTypeImport),
        ("plain-type-named", EdgeKind::SymbolImport),
    ] {
        let symbol = NodeId::symbol(dir.path().join(format!("src/{barrel}.mts")), "Queue");
        assert!(edges
            .iter()
            .any(|(target, edge)| target == &symbol && *edge == kind));
        let suffix = format!("{barrel}.mts#Queue");
        assert!(
            !edges
                .iter()
                .any(|(target, edge)| *edge == EdgeKind::SymbolImportUnknown
                    && matches!(target, NodeId::Module(name) if name.ends_with(&suffix))),
            "{barrel}: {edges:#?}"
        );
    }
    let shared = NodeId::symbol(dir.path().join("src/diamond.mts"), "shared");
    assert!(edges
        .iter()
        .any(|(target, kind)| target == &shared && *kind == EdgeKind::SymbolImport));
    assert!(!edges
        .iter()
        .any(|(target, kind)| *kind == EdgeKind::SymbolImportUnknown
            && matches!(target, NodeId::Module(name) if name.ends_with("diamond.mts#shared"))));
    let typed_name = NodeId::symbol(dir.path().join("src/typed-named.mts"), "QueueType");
    assert!(edges
        .iter()
        .any(|(target, kind)| target == &typed_name && *kind == EdgeKind::SymbolTypeImport));
    let plain_type = NodeId::symbol(dir.path().join("src/plain-type-named.mts"), "Options");
    assert!(edges
        .iter()
        .any(|(target, kind)| target == &plain_type && *kind == EdgeKind::SymbolTypeImport));
    for consumer in [
        "plain-type-runtime-consumer.mts",
        "plain-type-dynamic-consumer.mts",
        "plain-type-folded-consumer.mts",
    ] {
        let consumer_edges = graph
            .dependencies_of_node(&NodeId::file(dir.path().join(format!("src/{consumer}"))))
            .unwrap();
        assert!(
            consumer_edges.iter().any(|(target, kind)| {
                *kind == EdgeKind::SymbolImportUnknown
                    && matches!(target, NodeId::Module(name) if name.ends_with("plain-type-named.mts#Options"))
            }),
            "{consumer}: {consumer_edges:#?}"
        );
    }
    let erased_edges = graph
        .dependencies_of_node(&NodeId::file(
            dir.path().join("src/plain-type-erased-consumer.mts"),
        ))
        .unwrap();
    assert!(
        !erased_edges.iter().any(|(target, kind)| {
            *kind == EdgeKind::SymbolImportUnknown
                && matches!(target, NodeId::Module(name) if name.ends_with("plain-type-named.mts#Options"))
        }),
        "{erased_edges:#?}"
    );
    let erased_type = NodeId::symbol(dir.path().join("src/plain-type-named.mts"), "Options");
    assert!(erased_edges
        .iter()
        .any(|(target, kind)| target == &erased_type && *kind == EdgeKind::SymbolTypeImport));
    assert!(!erased_edges
        .iter()
        .any(|(target, kind)| target == &erased_type && *kind == EdgeKind::SymbolImport));
    let relay_edges = graph
        .dependencies_of_node(&NodeId::file(dir.path().join("src/plain-type-relay.mts")))
        .unwrap();
    assert!(
        relay_edges.iter().any(|(target, kind)| {
            *kind == EdgeKind::SymbolImportUnknown
                && matches!(target, NodeId::Module(name) if name.ends_with("plain-type-named.mts#Options"))
        }),
        "{relay_edges:#?}"
    );
    let runtime_name = NodeId::symbol(dir.path().join("src/runtime-named.mts"), "Queue");
    assert!(graph.dependencies_of_node(&runtime_name).into_iter().flatten().any(|(target, kind)|
        *kind == EdgeKind::SymbolReexport && matches!(target, NodeId::Module(name) if name.replace('\\', "/").ends_with("runtime-named/queue.js#OriginalQueue"))));
    let typed_origin = NodeId::symbol(dir.path().join("src/typed-named.mts"), "QueueType");
    assert!(graph.dependencies_of_node(&typed_origin).into_iter().flatten().any(|(target, kind)|
        *kind == EdgeKind::SymbolTypeReexport && matches!(target, NodeId::Module(name) if name.replace('\\', "/").ends_with("typed-named/queue.d.ts#OriginalQueue"))));
    let escaped = NodeId::symbol(dir.path().join("src/escaped-adapter.mts"), "Queue");
    assert!(!graph
        .dependencies_of_node(&escaped)
        .into_iter()
        .flatten()
        .any(|(target, _)| matches!(target, NodeId::Module(_))));
    let local = NodeId::file(dir.path().join("src/escaped.mjs"));
    let local_symbol = NodeId::symbol(dir.path().join("src/escaped.mjs"), "Queue");
    assert!(graph
        .dependencies_of_node(&local)
        .into_iter()
        .flatten()
        .any(|(target, _)| target == &local_symbol));
    let types = NodeId::file(dir.path().join("src/types.mts"));
    let value = NodeId::symbol(dir.path().join("src/types.mts"), "valueOnly");
    assert!(!graph
        .dependencies_of_node(&types)
        .into_iter()
        .flatten()
        .any(|(target, _)| target == &value));
}

#[test]
fn a_specifier_export_of_a_value_and_a_type_keeps_both_links() {
    let (dir, graph) = graph("external-star-exports-controls");
    let edges = |node: &NodeId| {
        graph
            .dependencies_of_node(node)
            .unwrap()
            .iter()
            .map(|(target, kind)| (target.clone(), *kind))
            .collect::<Vec<_>>()
    };
    let consumer = edges(&NodeId::file(
        dir.path().join("src/merged-named-consumer.mts"),
    ));
    for name in ["Inline", "Merged"] {
        let symbol = NodeId::symbol(dir.path().join("src/merged-named.mts"), name);
        assert!(
            consumer.contains(&(symbol.clone(), EdgeKind::SymbolTypeImport)),
            "{name}: {consumer:#?}"
        );
        let origin = format!("merged-named/entry.d.ts#{name}");
        assert!(
            edges(&symbol).iter().any(|(target, kind)| *kind == EdgeKind::SymbolTypeReexport
                && matches!(target, NodeId::Module(module) if module.replace('\\', "/").ends_with(&origin))),
            "{name}: {:#?}",
            edges(&symbol)
        );
    }
    assert!(
        !consumer
            .iter()
            .any(|(_, kind)| *kind == EdgeKind::SymbolImportUnknown),
        "{consumer:#?}"
    );
}

#[test]
fn an_import_with_a_local_type_counts_only_its_uses_beside_the_export() {
    let (dir, graph) = graph("merged-import-selectors");
    let shared = NodeId::symbol(dir.path().join("src/source.mts"), "shared");
    for (file, used) in [("reader", true), ("relay", false), ("default", false)] {
        let importer = NodeId::file(dir.path().join(format!("src/{file}.mts")));
        let edges = graph.dependencies_of_node(&importer).unwrap();
        assert_eq!(
            edges.contains(&(shared.clone(), EdgeKind::SymbolImport)),
            used,
            "{file}: {edges:#?}"
        );
        let export = NodeId::symbol(dir.path().join(format!("src/{file}.mts")), "shared");
        let relays = graph.dependencies_of_node(&export).unwrap();
        assert!(
            relays.contains(&(shared.clone(), EdgeKind::SymbolReexport))
                && !relays.contains(&(shared.clone(), EdgeKind::SymbolTypeReexport)),
            "{file} passes on the value: {relays:#?}"
        );
    }
}

#[test]
fn hidden_existing_baseurl_source_keeps_ownership_over_an_installed_package() {
    let (dir, graph) = graph("external-star-exports-hidden-local");
    assert!(dir.path().join("local-owned.mts").is_file());
    assert!(dir
        .path()
        .join("node_modules/local-owned/package.json")
        .is_file());
    let consumer = NodeId::file(dir.path().join("src/consumer.mts"));
    let edges = graph.dependencies_of_node(&consumer).unwrap();
    assert!(edges
        .iter()
        .any(|(node, kind)| *kind == EdgeKind::SymbolImportUnknown
            && matches!(node, NodeId::Module(name) if name.ends_with("barrel.mts#Queue"))));
    let barrel = NodeId::symbol(dir.path().join("src/barrel.mts"), "Queue");
    assert!(!graph.dependencies_of_node(&barrel).into_iter().flatten().any(|(node, kind)|
        *kind == EdgeKind::SymbolReexport && matches!(node, NodeId::Module(name) if name.replace('\\', "/").contains("node_modules/local-owned/entry.js#Queue"))));
}

fn split_graph() -> (PathBuf, DepGraph) {
    let root = fixture("workspace-main-field")
        .join("split")
        .canonicalize()
        .unwrap();
    let config = crate::codebase::ts_resolver::resolve_tsconfig(None, &root).unwrap();
    let graph = DepGraph::build_with_plan(
        &root,
        &config,
        GraphBuildPlan {
            symbols: true,
            symbol_import_selectors: true,
            ..GraphBuildPlan::imports_and_workspace()
        },
    )
    .unwrap();
    (root, graph)
}

#[test]
fn split_workspace_external_star_respects_compiler_miss() {
    let (root, graph) = split_graph();
    let consumer = NodeId::file(root.join("consumer.ts"));
    let edges = graph.dependencies_of_node(&consumer).unwrap();
    assert!(
        edges
            .iter()
            .any(|(_, kind)| *kind == EdgeKind::SymbolImportUnknown),
        "{edges:?}"
    );
}

#[test]
fn split_workspace_value_keeps_possible_declarations() {
    let (root, graph) = split_graph();
    let reader = root.join("reader.ts");
    let gap = graph
        .version_gaps()
        .iter()
        .find(|gap| gap.reader == reader)
        .unwrap();
    assert_eq!(
        gap.candidates,
        [
            root.join("packages/versioned/index.d.ts"),
            root.join("packages/versioned/modern/index.d.ts")
        ]
    );
    let edges = graph.dependencies_of_node(&NodeId::file(reader)).unwrap();
    assert!(edges
        .iter()
        .any(|(target, _)| *target == NodeId::file(root.join("packages/versioned/index.js"))));
}
