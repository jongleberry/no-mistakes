#[test]
fn symbol_index_basic_lookup() {
    let mut map: HashMap<PathBuf, Vec<(PathBuf, String, String, bool)>> = HashMap::new();
    map.insert(
        p("/src/b.mts"),
        vec![(
            p("/src/a.mts"),
            "alpha".to_string(),
            "alpha".to_string(),
            false,
        )],
    );
    let index = SymbolIndex::build(&map);
    let importers = index
        .importers_of(p("/src/a.mts").as_path(), "alpha")
        .unwrap();
    assert_eq!(importers.len(), 1);
    assert_eq!(importers[0].0.as_ref(), p("/src/b.mts").as_path());
}

#[test]
fn symbol_index_missing_returns_none() {
    let map: HashMap<PathBuf, Vec<(PathBuf, String, String, bool)>> = HashMap::new();
    let index = SymbolIndex::build(&map);
    assert!(index
        .importers_of(p("/src/a.mts").as_path(), "ghost")
        .is_none());
}

#[test]
fn symbol_index_caches_sorted_unique_file_importers_across_symbols_and_reexports() {
    let source = p("/src/source.mts");
    let importer_a = p("/src/a.mts");
    let importer_b = p("/src/b.mts");
    let map = HashMap::from([
        (
            importer_b.clone(),
            vec![
                (
                    source.clone(),
                    "beta".to_string(),
                    "beta".to_string(),
                    false,
                ),
                (
                    source.clone(),
                    "gamma".to_string(),
                    "gamma".to_string(),
                    true,
                ),
            ],
        ),
        (
            importer_a.clone(),
            vec![
                (
                    source.clone(),
                    "alpha".to_string(),
                    "alpha".to_string(),
                    false,
                ),
                (
                    source.clone(),
                    "beta".to_string(),
                    "aliasedBeta".to_string(),
                    false,
                ),
            ],
        ),
    ]);

    let index = SymbolIndex::build(&map);

    assert_eq!(index.file_importers(&source), vec![importer_a, importer_b]);
    assert_eq!(index.importers_of(&source, "beta").unwrap().len(), 2);
}

fn interned_path_hash(path: &std::sync::Arc<std::path::Path>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn symbol_index_interned_paths_from_distinct_pathbuf_allocations_sort_and_hash_equal() {
    use std::cmp::Ordering;
    use std::sync::Arc;

    let cases = [
        "/src/a.mts",
        "src/widget.ts",
        "/tmp/foo/bar.ts",
        "C:\\repo\\app\\index.ts",
    ];
    for path in cases {
        let left = PathBuf::from(path);
        let right = PathBuf::from(String::from(path));
        assert_ne!(
            left.as_os_str().as_encoded_bytes().as_ptr(),
            right.as_os_str().as_encoded_bytes().as_ptr(),
            "table case {path} should use distinct PathBuf allocations"
        );

        let interned_left = intern_symbol_index_path(&left);
        let interned_right = intern_symbol_index_path(&right);
        assert!(!Arc::ptr_eq(&interned_left, &interned_right));
        assert_eq!(interned_left, interned_right);
        assert_eq!(
            interned_path_hash(&interned_left),
            interned_path_hash(&interned_right)
        );
        assert_eq!(
            interned_left.as_os_str().cmp(interned_right.as_os_str()),
            Ordering::Equal
        );

        let source = PathBuf::from("/src/source.mts");
        let lookup = PathBuf::from(String::from("/src/source.mts"));
        let map = HashMap::from([(
            left.clone(),
            vec![(
                source.clone(),
                "alpha".to_string(),
                "alpha".to_string(),
                false,
            )],
        )]);
        let index = SymbolIndex::build(&map);
        assert!(index.importers_of(&lookup, "alpha").is_some());
        assert_eq!(index.file_importers(&lookup), vec![right]);
    }
}

#[test]
fn symbol_index_wide_fanout_query_preserves_each_distinct_source() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/queries/symbol-index-wide-fanout"),
    );
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let index = SymbolIndex::build_from_root(&root, &tsconfig).unwrap();
    let importer = root.join("src/importer.mts");

    // A wide fanout must retain one reverse-index row per source without
    // changing the importer ordering or symbol-level query results.
    for (source, symbol) in [
        ("source-a.mts", "alpha"),
        ("source-b.mts", "beta"),
        ("source-c.mts", "gamma"),
        ("source-d.mts", "delta"),
        ("source-e.mts", "epsilon"),
        ("source-f.mts", "zeta"),
    ] {
        let source = root.join("src").join(source);
        let importers = index.importers_of(&source, symbol).unwrap();
        assert_eq!(importers.len(), 1);
        assert_eq!(importers[0].0.as_ref(), importer.as_path());
        assert_eq!(index.file_importers(&source), vec![importer.clone()]);
    }
}

#[test]
fn symbol_index_bucket_initial_capacity_is_bounded_for_wide_fanout() {
    assert_eq!(source_bucket_initial_capacity(0), 0);
    assert_eq!(source_bucket_initial_capacity(8), 8);
    assert_eq!(
        source_bucket_initial_capacity(2_048),
        MAX_SOURCE_BUCKET_INITIAL_CAPACITY
    );
}

#[test]
fn symbol_index_symbol_capacity_tracks_distinct_names_and_preserves_aliases() {
    const ROWS: usize = 64;
    const SYMBOLS: usize = 4;
    let source = p("/src/source.mts");
    let importer = p("/src/importer.mts");
    let entries = (0..ROWS)
        .map(|row| {
            (
                source.clone(),
                format!("symbol-{}", row % SYMBOLS),
                format!("alias-{row}"),
                row.is_multiple_of(3),
            )
        })
        .collect();
    let index = SymbolIndex::build(&HashMap::from([(importer.clone(), entries)]));
    let source_index = index.sources.get(source.as_path()).unwrap();

    assert_eq!(source_index.by_symbol.len(), SYMBOLS);
    // Equality alone would miss reserving 64 buckets for four symbol names.
    // Avoid tying the guard to a particular hash-table growth factor.
    assert!(source_index.by_symbol.capacity() < ROWS);
    assert_eq!(index.file_importers(&source), vec![importer.clone()]);
    for symbol in 0..SYMBOLS {
        let records = index
            .importers_of(&source, &format!("symbol-{symbol}"))
            .unwrap();
        assert_eq!(records.len(), ROWS / SYMBOLS);
        for (offset, (path, local, reexport)) in records.iter().enumerate() {
            let row = symbol + offset * SYMBOLS;
            assert_eq!(path.as_ref(), importer.as_path());
            assert_eq!(local.as_ref(), format!("alias-{row}"));
            assert_eq!(*reexport, row.is_multiple_of(3));
        }
    }
}

#[test]
fn symbol_index_internal_tables_use_fx_hash_for_interned_keys() {
    let index = include_str!("../symbol_index.rs");
    let interner = include_str!("../symbol_index_intern.rs");
    assert!(index.contains("sources: FxHashMap<Arc<Path>, SourceIndex>"));
    assert!(index.contains("by_symbol: FxHashMap<Arc<str>, Vec<ImporterRecord>>"));
    assert!(interner.contains("type SourceBuckets = FxHashMap"));
    assert!(interner.contains("paths: FxHashMap<Arc<Path>, ()>"));
    assert!(interner.contains("strings: FxHashMap<Arc<str>, ()>"));
}

#[test]
fn mixed_type_imports_create_type_and_runtime_dependency_edges() {
    let source =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/importers/dual-type-target");
    let dir = crate::test_support::materialize_saved_fixture(&source);
    crate::test_support::git_init(dir.path());
    crate::test_support::git_add_all(dir.path());
    let root = crate::codebase::ts_resolver::normalize_path(dir.path());
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph_files = GraphFiles::discover(&root);
    let tsconfig_catalog =
        TsConfigCatalog::from_visible(&root, std::slice::from_ref(&root), graph_files.all());
    let session =
        crate::codebase::analysis_session::AnalysisSession::new(crate::diagnostics::current());
    let graph = DepGraph::build_with_plan_files_options_and_facts(
        GraphEdgeBuildInputs {
            route_projection: Default::default(),
            root: &root,
            tsconfig: &tsconfig,
            tsconfig_catalog: Some(&tsconfig_catalog),
            plan: GraphBuildPlan::all(),
            workspace: None,
            graph_files: &graph_files,
            config_options: None,
            playwright_settings: Default::default(),
            config_path: None,
            dotnet_facts: None,
            swift_facts: None,
            swift_reverse_seeds: None,
            import_resolution_cache: None,
            visible_paths: None,
            workflow_documents: None,
            interner: session.interner_arc(),
        },
        None,
        SuppliedFactPolicy::FillSparse,
        std::sync::Arc::clone(&session),
    )
    .unwrap();
    let types = root.join("packages/api/types.ts");
    let runtime = root.join("packages/api/runtime.ts");

    for consumer in ["src/import-consumer.ts", "src/reexport-consumer.ts"] {
        let importer = root.join(consumer);
        assert_eq!(
            graph.resolved_import_file_for_kind(&importer, "@fixture/dual-api", ImportKind::Type),
            Some(types.as_path())
        );
        assert_eq!(
            graph.resolved_import_file_for_kind(&importer, "@fixture/dual-api", ImportKind::Static),
            Some(types.as_path())
        );
        let node = NodeId::file(importer);
        let edges = graph.dependencies_of_node(&node).unwrap();
        assert!(
            edges.iter().any(|(target, kind)| {
                target == &NodeId::file(types.clone()) && *kind == EdgeKind::WorkspaceTypeImport
            }),
            "missing type edge for {consumer}: {edges:#?}"
        );
        assert!(
            edges.iter().any(|(target, kind)| {
                target == &NodeId::file(types.clone()) && *kind == EdgeKind::WorkspaceImport
            }),
            "missing TypeScript value edge for {consumer}: {edges:#?}"
        );
        assert!(
            edges.iter().any(|(target, kind)| {
                target == &NodeId::file(runtime.clone()) && *kind == EdgeKind::WorkspaceImport
            }),
            "missing runtime edge for {consumer}: {edges:#?}"
        );
    }

    let fact_plan = TsFactPlan {
        module_reads: true,
        ..TsFactPlan::imports_and_symbols()
    };
    let facts = collect_ts_facts(graph_files.indexable(), fact_plan);
    let dataset = crate::codebase::analysis_dataset::AnalysisDataset::new_observed(
        &root,
        session.observer().cloned(),
    );
    let workspace = dataset.workspace();
    let index = SymbolIndex::build_from_facts_workspace_resolution_cache_and_session(
        GlobMatchInputs::new(&root, &tsconfig, Some(&tsconfig_catalog), &graph_files),
        &facts,
        SymbolIndexWorkspaceProjections {
            workspace: &workspace,
            created_require: &workspace,
        },
        None,
        &session,
    );
    let type_importers = index.importers_of(&types, "Draft").unwrap();
    for consumer in [
        "src/import-consumer.ts",
        "src/reexport-consumer.ts",
        "src/type-import-consumer.ts",
        "src/type-reexport-consumer.ts",
    ] {
        assert!(
            type_importers
                .iter()
                .any(|(path, _, _)| { path.as_ref() == root.join(consumer).as_path() }),
            "missing reverse type row for {consumer}: {type_importers:#?}"
        );
    }
    let typescript_runtime_importers = index.importers_of(&types, "runtime").unwrap();
    assert_eq!(
        typescript_runtime_importers.len(),
        2,
        "{typescript_runtime_importers:#?}"
    );
    let runtime_importers = index.importers_of(&runtime, "runtime").unwrap();
    assert_eq!(runtime_importers.len(), 2, "{runtime_importers:#?}");
}
