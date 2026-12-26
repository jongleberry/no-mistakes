use super::*;

#[test]
fn node_symbol_selectors_keep_dynamic_and_static_loads_distinct() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/workspace-node-symbols/fixture")
        .canonicalize()
        .unwrap();
    let files = GraphFiles::discover(&root);
    let mut visible = files.all().to_vec();
    visible.push(root.join("tsconfig.json"));
    let catalog = TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), &visible);
    let config = TsConfig::default();
    let mut inputs = call_resolution_inputs(&root, &config, &files);
    inputs.tsconfig_catalog = Some(&catalog);
    inputs.plan = GraphBuildPlan::imports_and_workspace();
    inputs.plan.symbols = true;
    inputs.plan.symbol_import_selectors = true;
    let graph = DepGraph::build_with_plan_files_options_and_facts(
        inputs,
        None,
        SuppliedFactPolicy::FillSparse,
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current()),
    )
    .unwrap();
    let file = |name| NodeId::file(root.join(name));
    let entries = ["esm.mts", "common.cts"];
    for (reader, name, expected) in [
        ("mixed.cts", "late", "esm.mts"),
        ("mixed.cts", "bound", "common.cts"),
        ("mixed.cts", "sync", "common.cts"),
        ("mixed.mts", "bound", "esm.mts"),
        ("dynamic.cts", "late", "esm.mts"),
        ("folded.cts", "late", "esm.mts"),
        ("control.cts", "spare", "common.cts"),
    ] {
        let owners: Vec<_> = entries
            .into_iter()
            .filter(|target| {
                let symbol = NodeId::symbol(root.join(target), name);
                has_edge(&graph, file(reader), symbol, EdgeKind::SymbolImport)
            })
            .collect();
        assert_eq!(owners, [expected], "{reader}#{name}");
    }
    for target in entries {
        for (reader, kind) in [
            ("folded.cts", EdgeKind::DynamicImport),
            ("unknown.cts", EdgeKind::SymbolImportUnknown),
        ] {
            assert_eq!(
                has_edge(&graph, file(reader), file(target), kind),
                target == "esm.mts",
                "{reader} -> {target} via {kind:?}"
            );
        }
    }
}

fn fixture_graph(selectors: bool) -> (tempfile::TempDir, DepGraph) {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/graph/symbol-import-selectors");
    let dir = crate::test_support::materialize_saved_fixture(&source);
    crate::test_support::git_init(dir.path());
    crate::test_support::git_add_all(dir.path());
    let config = TsConfig {
        dir: dir.path().to_path_buf(),
        paths: vec![("@app/*".to_string(), vec!["./app/*".to_string()])],
        paths_dir: dir.path().to_path_buf(),
        base_url: None,
    };
    let graph = DepGraph::build_with_plan(
        dir.path(),
        &config,
        GraphBuildPlan {
            symbols: true,
            symbol_import_selectors: selectors,
            ..Default::default()
        },
    )
    .unwrap();
    (dir, graph)
}

fn has_edge(graph: &DepGraph, from: NodeId, to: NodeId, kind: EdgeKind) -> bool {
    graph
        .dependencies_of_node(&from)
        .into_iter()
        .flatten()
        .any(|(target, edge)| target == &to && edge == &kind)
}

#[test]
fn syntactic_selectors_include_unused_imports_and_type_alias_relays() {
    let (dir, graph) = fixture_graph(true);
    let file = |name| NodeId::file(dir.path().join(name));
    let symbol = |name, export| NodeId::symbol(dir.path().join(name), export);
    for name in ["other", "default"] {
        assert!(has_edge(
            &graph,
            file("consumer.mts"),
            symbol("source.mts", name),
            EdgeKind::SymbolImport
        ));
    }
    assert!(has_edge(
        &graph,
        file("consumer.mts"),
        symbol("barrel.mts", "Contract"),
        EdgeKind::SymbolTypeImport
    ));
    assert!(has_edge(
        &graph,
        symbol("barrel.mts", "Contract"),
        symbol("source.mts", "Contract"),
        EdgeKind::SymbolTypeReexport
    ));
    assert!(has_edge(
        &graph,
        symbol("barrel.mts", "renamed"),
        symbol("alias.mts", "renamed"),
        EdgeKind::SymbolReexport
    ));
    assert!(has_edge(
        &graph,
        symbol("alias.mts", "renamed"),
        symbol("source.mts", "wanted"),
        EdgeKind::SymbolReexport
    ));
    // A local import/export alias relays usage; it does not consume the export.
    assert!(!has_edge(
        &graph,
        file("alias.mts"),
        symbol("source.mts", "wanted"),
        EdgeKind::SymbolImport
    ));
}

#[test]
fn unresolved_selectors_remain_explicit_and_bounded_namespace_edges_are_retained() {
    let (dir, graph) = fixture_graph(true);
    let from = NodeId::file(dir.path().join("unknown.mts"));
    let edges = graph.dependencies_of_node(&from).unwrap();
    let unknowns: Vec<_> = edges
        .iter()
        .filter(|(_, kind)| **kind == EdgeKind::SymbolImportUnknown)
        .collect();
    for suffix in [
        "ambiguous.mts#wanted",
        "ambiguous.mts#default",
        "source.mts#absent",
        "./missing.mjs",
    ] {
        assert!(
            unknowns
                .iter()
                .any(|(node, _)| matches!(node, NodeId::Module(name) if name.ends_with(suffix))),
            "{suffix}: {unknowns:?}"
        );
    }
    assert!(has_edge(
        &graph,
        from,
        NodeId::file(dir.path().join("source.mts")),
        EdgeKind::SymbolImportUnknown
    ));
}

#[test]
fn selector_edges_are_absent_from_legacy_graph_plans() {
    assert!(!GraphBuildPlan::all().symbol_import_selectors);
    let (_dir, graph) = fixture_graph(false);
    for file in graph.all_files() {
        assert!(graph
            .dependencies_of_node(file)
            .into_iter()
            .flatten()
            .all(|(_, kind)| !matches!(
                kind,
                EdgeKind::SymbolImport | EdgeKind::SymbolReexport | EdgeKind::SymbolImportUnknown
            )));
    }
}

#[test]
fn type_import_references_are_unknown_but_assets_are_outside_the_export_catalog() {
    let (dir, graph) = fixture_graph(true);
    assert!(has_edge(
        &graph,
        NodeId::file(dir.path().join("type-reference.mts")),
        NodeId::file(dir.path().join("source.mts")),
        EdgeKind::SymbolImportUnknown
    ));
    // `import('x').Name` is a proven symbol consumer, not an unknown selector.
    let qualified = NodeId::file(dir.path().join("type-qualified.mts"));
    assert!(has_edge(
        &graph,
        qualified.clone(),
        NodeId::symbol(dir.path().join("source.mts"), "Contract"),
        EdgeKind::SymbolTypeImport
    ));
    assert!(graph
        .dependencies_of_node(&qualified)
        .into_iter()
        .flatten()
        .all(|(_, kind)| *kind != EdgeKind::SymbolImportUnknown));
    assert!(graph
        .dependencies_of_node(&NodeId::file(dir.path().join("asset.mts")))
        .into_iter()
        .flatten()
        .all(|(_, kind)| *kind != EdgeKind::SymbolImportUnknown));
}

#[test]
fn missing_configured_aliases_are_unknown_but_external_packages_are_not() {
    let (dir, graph) = fixture_graph(true);
    let from = NodeId::file(dir.path().join("aliases.mts"));
    let edges = graph.dependencies_of_node(&from).unwrap();
    assert!(edges
        .iter()
        .any(|(target, kind)| *kind == EdgeKind::SymbolImportUnknown
            && matches!(target, NodeId::Module(name) if &**name == "@app/missing")));
    assert!(edges
        .iter()
        .all(|(target, kind)| *kind != EdgeKind::SymbolImportUnknown
            || !matches!(target, NodeId::Module(name) if &**name == "unrelated-external-package")));
}

#[test]
fn namespace_reexport_relays_and_missing_named_reexports_preserve_uncertainty() {
    let (dir, graph) = fixture_graph(true);
    for barrel in ["namespace-direct.mts", "namespace-local.mts"] {
        assert!(has_edge(
            &graph,
            NodeId::file(dir.path().join(barrel)),
            NodeId::file(dir.path().join("source.mts")),
            EdgeKind::SymbolImportUnknown
        ));
        assert!(has_edge(
            &graph,
            NodeId::file(dir.path().join("namespace-consumer.mts")),
            NodeId::symbol(dir.path().join(barrel), "namespace"),
            EdgeKind::SymbolImport
        ));
    }
    let missing = NodeId::file(dir.path().join("missing-relay.mts"));
    assert!(graph
        .dependencies_of_node(&missing)
        .into_iter()
        .flatten()
        .any(|(target, kind)| {
            *kind == EdgeKind::SymbolImportUnknown
                && matches!(target, NodeId::Module(name) if name.ends_with("source.mts#absent"))
        }));
    assert!(has_edge(
        &graph,
        NodeId::symbol(dir.path().join("missing-relay.mts"), "renamedAbsent"),
        NodeId::symbol(dir.path().join("source.mts"), "absent"),
        EdgeKind::SymbolReexport
    ));
}

#[test]
fn semantic_type_import_records_distinguish_multiline_declarations_and_same_line_references() {
    let (dir, graph) = fixture_graph(true);
    let source = dir.path().join("source.mts");
    let multiline = NodeId::file(dir.path().join("multiline-type.mts"));
    assert!(has_edge(
        &graph,
        multiline.clone(),
        NodeId::symbol(&source, "Contract"),
        EdgeKind::SymbolTypeImport
    ));
    assert!(graph
        .dependencies_of_node(&multiline)
        .into_iter()
        .flatten()
        .all(|(_, kind)| *kind != EdgeKind::SymbolImportUnknown));
    let mixed = NodeId::file(dir.path().join("mixed-type.mts"));
    assert!(has_edge(
        &graph,
        mixed.clone(),
        NodeId::symbol(&source, "Contract"),
        EdgeKind::SymbolTypeImport
    ));
    assert!(has_edge(
        &graph,
        mixed,
        NodeId::file(source),
        EdgeKind::SymbolImportUnknown
    ));
}

#[test]
fn every_unknown_selector_edge_retains_its_prepared_source_evidence() {
    let (_dir, graph) = fixture_graph(true);
    let mut reasons = std::collections::BTreeSet::new();
    let unknowns: Vec<_> = graph
        .edges
        .iter_edges()
        .filter(|(_, _, kind)| **kind == EdgeKind::SymbolImportUnknown)
        .collect();
    assert!(!unknowns.is_empty());
    for (from, to, _) in unknowns {
        let importer = from.as_file().unwrap();
        let sites = graph.unknown_selector_sites(importer, to);
        assert!(
            !sites.is_empty(),
            "missing source evidence for {from:?} -> {to:?}"
        );
        for site in sites {
            assert!(
                site.line > 0 && !site.specifier.is_empty() && !site.reason.is_empty(),
                "{site:?}"
            );
            reasons.insert(site.reason);
        }
    }
    for reason in [
        "namespace selector",
        "namespace re-export selector",
        "type import selector",
        "dynamic or require selector",
        "unresolved named selector",
        "unresolved re-export selector",
    ] {
        assert!(
            reasons.contains(reason),
            "missing constructor coverage: {reason}"
        );
    }
}

#[test]
fn barrel_reexport_selectors_emit_symbol_nodes_only_for_pure_barrels() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let non_pure_root = repo_root
        .join("test-cases/codebase-analysis/playwright-non-pure-barrel/fixture")
        .canonicalize()
        .unwrap();
    let mut plan = GraphBuildPlan::imports_and_workspace();
    plan.barrel_reexport_selectors = true;
    let non_pure_graph =
        DepGraph::build_with_plan(&non_pure_root, &TsConfig::default(), plan).unwrap();
    let non_pure_symbols = non_pure_graph
        .traversal_edges()
        .iter_edges()
        .filter(|(from, to, _)| {
            matches!(from, NodeId::Symbol { .. }) || matches!(to, NodeId::Symbol { .. })
        })
        .count();
    assert_eq!(
        non_pure_symbols, 0,
        "non-pure barrel fixture must not emit any export-level symbol nodes or edges"
    );
    assert!(non_pure_graph.barrel_reexport_index().is_empty());

    let mut merged_plan = plan;
    merged_plan.symbol_import_selectors = true;
    let merged_graph =
        DepGraph::build_with_plan(&non_pure_root, &TsConfig::default(), merged_plan).unwrap();
    let merged_index = merged_graph.barrel_reexport_index();
    let migrate = FileNode::new(non_pure_root.join("backend/migrate.mts").into());
    let runner = FileNode::new(non_pure_root.join("backend/runner.mts").into());
    let refresh = FileNode::new(non_pure_root.join("backend/refresh.mts").into());
    assert!(!merged_index.is_pure_reexport(&migrate, &runner));
    assert!(!merged_index.is_pure_reexport(&migrate, &refresh));

    let pure_root = repo_root
        .join("test-cases/codebase-analysis/playwright-http-wrappers-barrel/fixture")
        .canonicalize()
        .unwrap();
    let pure_graph = DepGraph::build_with_plan(&pure_root, &TsConfig::default(), plan).unwrap();
    let pure_index = pure_graph.barrel_reexport_index();
    assert!(!pure_index.is_empty());
    let barrel = FileNode::new(pure_root.join("web/http/index.ts").into());
    let orders = FileNode::new(pure_root.join("web/http/orders.ts").into());
    assert!(pure_index.is_pure_reexport(&barrel, &orders));
    let non_barrel_symbol_edges = pure_graph
        .traversal_edges()
        .iter_edges()
        .filter(|(from, _, kind)| {
            matches!(
                kind,
                EdgeKind::SymbolReexport | EdgeKind::SymbolTypeReexport
            ) && !matches!(from, NodeId::Symbol { file, .. } if file.as_ref().ends_with("index.ts") || file.as_ref().ends_with("star-barrel.ts"))
        })
        .count();
    assert_eq!(non_barrel_symbol_edges, 0);
}

#[test]
fn barrel_reexport_selectors_cover_type_reexports_namespaces_and_inline_type_imports() {
    let fixture_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase/dependencies/barrel-selectors-coverage")
        .canonicalize()
        .unwrap();
    let mut plan = GraphBuildPlan::imports_and_workspace();
    plan.barrel_reexport_selectors = true;
    let graph = DepGraph::build_with_plan(&fixture_root, &TsConfig::default(), plan).unwrap();
    let index = graph.barrel_reexport_index();
    let barrel = FileNode::new(fixture_root.join("barrel.ts").into());
    let alpha = FileNode::new(fixture_root.join("alpha.ts").into());
    let beta = FileNode::new(fixture_root.join("beta.ts").into());
    let consumer = FileNode::new(fixture_root.join("consumer.ts").into());
    let dynamic_consumer = FileNode::new(fixture_root.join("dynamic-consumer.ts").into());
    let created_require_consumer =
        FileNode::new(fixture_root.join("created-require-consumer.ts").into());
    let same_line_inline_type_consumer = FileNode::new(
        fixture_root
            .join("same-line-inline-type-consumer.ts")
            .into(),
    );
    let named_type_only_consumer =
        FileNode::new(fixture_root.join("named-type-only-consumer.ts").into());

    assert!(index.is_pure_reexport(&barrel, &beta));
    assert!(!index.is_pure_reexport(&barrel, &alpha));
    assert!(index.has_unknown_import(&consumer, &barrel));
    assert!(index.has_side_effect_import(&consumer, &barrel));
    assert!(index.has_unknown_import(&dynamic_consumer, &barrel));
    assert!(index.has_unknown_import(&created_require_consumer, &barrel));
    assert!(index.has_unknown_import(&same_line_inline_type_consumer, &barrel));
    assert!(!index.has_unknown_import(&named_type_only_consumer, &barrel));
    assert!(!index.triggers_fallback(&named_type_only_consumer, &barrel));
    assert!(graph
        .traversal_edges()
        .iter_edges()
        .any(|(_, _, kind)| *kind == EdgeKind::SymbolTypeReexport));
    assert!(graph
        .traversal_edges()
        .iter_edges()
        .any(|(_, _, kind)| *kind == EdgeKind::SymbolTypeImport));
}

#[test]
fn vitest_barrel_runtime_skips_external_import_actual_targets() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let root = repo_root
        .join("test-cases/codebase-analysis/vitest-barrel-by-export/fixture")
        .canonicalize()
        .unwrap();
    let mut plan = GraphBuildPlan::imports_and_workspace();
    plan.barrel_reexport_selectors = true;
    plan.vitest_barrel_runtime = true;

    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), plan).unwrap();
    let importer = NodeId::file(root.join("tests/import-actual.test.ts"));
    let barrel = NodeId::file(root.join("ambient/index.ts"));
    let edges: Vec<_> = graph
        .traversal_edges()
        .iter_edges()
        .map(|(from, to, kind)| CanonicalEdge::new(from.clone(), to.clone(), *kind))
        .collect();
    assert!(
        edges.iter().any(|edge| {
            edge.from == importer && edge.to == barrel && edge.kind == EdgeKind::DynamicImport
        }),
        "direct Vitest import must retain the local barrel runtime edge"
    );
    assert!(
        !edges.iter().any(|edge| {
            edge.from == importer
                && edge.to == NodeId::module("node:path")
                && edge.kind == EdgeKind::DynamicImport
        }),
        "external Vitest import targets must not become repository runtime edges"
    );
}

#[test]
fn barrel_consumers_select_only_their_own_load_condition() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/codebase/dependencies/barrel-load-conditions")
        .canonicalize()
        .unwrap();
    let mut plan = GraphBuildPlan::imports_and_workspace();
    plan.barrel_reexport_selectors = true;
    let graph = DepGraph::build_with_plan(&root, &TsConfig::default(), plan).unwrap();
    for (consumer, expected) in [
        ("consumer.cts", "classic.ts"),
        ("consumer.mts", "modern.ts"),
    ] {
        for barrel in ["classic.ts", "modern.ts"] {
            assert_eq!(
                has_edge(
                    &graph,
                    NodeId::file(root.join(consumer)),
                    NodeId::symbol(root.join(barrel), "draw"),
                    EdgeKind::SymbolImport,
                ),
                barrel == expected,
                "{consumer} -> {barrel}"
            );
        }
    }
}
