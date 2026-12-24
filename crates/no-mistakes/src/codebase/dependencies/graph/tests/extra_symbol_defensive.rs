#[test]
fn symbol_edge_helpers_cover_defensive_symbol_branches() {
    use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
    use crate::codebase::ts_symbols::{Export, FileSymbols, NamedImport};

    let current = p("/repo/src/current.mts");
    let barrel = p("/repo/src/barrel.mts");
    let mid = p("/repo/src/mid.mts");
    let source = p("/repo/src/source.mts");
    let mut visible = crate::fx::fx_set();
    visible.insert(current.clone());
    visible.insert(barrel.clone());
    visible.insert(mid.clone());
    visible.insert(source.clone());
    let tsconfig = TsConfig {
        dir: p("/repo"),
        paths: vec![],
        paths_dir: p("/repo"),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    let workspace = Default::default();
    let mut facts = TsFactMap::new();

    assert!(!target_export_is_type(&source, "missing", &facts));
    assert_eq!(
        namespace_file_node(
            &ImportedSymbolTarget::Node {
                node: NodeId::module("pkg"),
                kind: EdgeKind::Import,
            },
            &crate::codebase::analysis_session::PathInterner::new()
        ),
        (NodeId::module("pkg"), EdgeKind::Import)
    );

    let non_reexport = Export {
        name: "plain".to_string(),
        local: None,
        kind: ExportKind::Function,
        line: 1,
        is_type_only: false,
         is_require: false,
    };
    facts.insert(
        current.clone(),
        TsFileFacts {
            symbols: Some(std::sync::Arc::new(FileSymbols {
                exports: vec![non_reexport.clone()],
                ..FileSymbols::default()
            })),
            ..TsFileFacts::default()
        },
    );
    let current_symbols = facts
        .get_ts_facts(&current)
        .unwrap()
        .symbols
        .as_ref()
        .unwrap();
    let graph_files = GraphFiles::from_files(visible.iter().cloned().collect());
    let inputs = ExportEdgeInputs {
        path: &current,
        symbols: current_symbols,
        facts: &facts,
        resolver: &resolver,
        workspace: &workspace,
        visible_files: &visible,
        graph_files: &graph_files,
        interner: &crate::codebase::analysis_session::PathInterner::new(),
    };
    assert!(resolve_nested_star_reexport(
        &inputs,
        &current,
        &non_reexport,
        &HashSet::new(),
        StarReexportKind {
            export_is_type_only: false,
            source_kind: EdgeKind::Import,
        },
    )
    .is_none());

    let direct_symbols = FileSymbols {
        exports: vec![non_reexport],
        ..FileSymbols::default()
    };
    let direct_inputs = ExportEdgeInputs {
        path: &current,
        symbols: &direct_symbols,
        facts: &facts,
        resolver: &resolver,
        workspace: &workspace,
        visible_files: &visible,
        graph_files: &graph_files,
        interner: &crate::codebase::analysis_session::PathInterner::new(),
    };
    let star_self = Export {
        name: "*".to_string(),
        local: None,
        kind: ExportKind::ReExport {
            source: "./source.mts".to_string(),
            imported: "*".to_string(),
        },
        line: 2,
        is_type_only: false,
         is_require: false,
    };
    let mut edges = Vec::new();
    collect_direct_reexport_edge(
        &direct_inputs,
        &star_self,
        "*",
        &mut edges,
        &crate::codebase::analysis_session::PathInterner::new(),
    );
    assert!(edges.is_empty());

    facts.insert(
        barrel.clone(),
        TsFileFacts {
            symbols: Some(std::sync::Arc::new(FileSymbols {
                exports: vec![Export {
                    name: "api".to_string(),
                    local: None,
                    kind: ExportKind::ReExport {
                        source: "./mid.mts".to_string(),
                        imported: "api".to_string(),
                    },
                    line: 1,
                    is_type_only: false,
                     is_require: false,
                }],
                ..FileSymbols::default()
            })),
            ..TsFileFacts::default()
        },
    );
    facts.insert(
        mid.clone(),
        TsFileFacts {
            symbols: Some(std::sync::Arc::new(FileSymbols {
                exports: vec![Export {
                    name: "api".to_string(),
                    local: None,
                    kind: ExportKind::ReExport {
                        source: "./source.mts".to_string(),
                        imported: "*".to_string(),
                    },
                    line: 1,
                    is_type_only: false,
                     is_require: false,
                }],
                ..FileSymbols::default()
            })),
            ..TsFileFacts::default()
        },
    );
    assert_eq!(
        resolve_reexported_namespace_member(
            &barrel,
            "api",
            "alpha",
            EdgeKind::Import,
            ReexportNamespaceInputs {
                facts: &facts,
                resolver: &resolver,
                workspace: &workspace,
                visible_files: &visible,
                graph_files: &graph_files,
                interner: &crate::codebase::analysis_session::PathInterner::new(),
            },
        ),
        Some((NodeId::symbol(source.clone(), "alpha"), EdgeKind::Import,))
    );

    // `export * as api` is one value. A sibling named re-export is not a star.
    facts.insert(
        source.clone(),
        TsFileFacts {
            symbols: Some(std::sync::Arc::new(FileSymbols {
                exports: vec![Export {
                    name: "wanted".to_string(),
                    local: None,
                    kind: ExportKind::Function,
                    line: 1,
                    is_type_only: false,
                     is_require: false,
                }],
                ..FileSymbols::default()
            })),
            ..TsFileFacts::default()
        },
    );
    let mixed = p("/repo/src/mixed.mts");
    facts.insert(
        mixed.clone(),
        TsFileFacts {
            symbols: Some(std::sync::Arc::new(FileSymbols {
                exports: vec![
                    Export {
                        name: "other".to_string(),
                        local: None,
                        kind: ExportKind::ReExport {
                            source: "./source.mts".to_string(),
                            imported: "wanted".to_string(),
                        },
                        line: 1,
                        is_type_only: false,
                         is_require: false,
                    },
                    Export {
                        name: "*".to_string(),
                        local: None,
                        kind: ExportKind::ReExport {
                            source: "./source.mts".to_string(),
                            imported: "*".to_string(),
                        },
                        line: 2,
                        is_type_only: false,
                         is_require: false,
                    },
                ],
                ..FileSymbols::default()
            })),
            ..TsFileFacts::default()
        },
    );
    let origin_inputs = ExportEdgeInputs {
        path: &mixed,
        symbols: facts
            .get_ts_facts(&mixed)
            .unwrap()
            .symbols
            .as_ref()
            .unwrap(),
        facts: &facts,
        resolver: &resolver,
        workspace: &workspace,
        visible_files: &visible,
        graph_files: &graph_files,
        interner: &crate::codebase::analysis_session::PathInterner::new(),
    };
    let mut seen = HashSet::new();
    assert_eq!(
        star_export_origin(
            &origin_inputs,
            &mid,
            "api",
            &StarExportNamespace::Value,
            &mut seen,
        ),
        Some((mid.clone(), "api".to_string()))
    );
    seen.clear();
    assert_eq!(
        star_export_origin(
            &origin_inputs,
            &mixed,
            "wanted",
            &StarExportNamespace::Value,
            &mut seen,
        ),
        Some((source.clone(), "wanted".to_string()))
    );

    let cycle = p("/repo/src/cycle.mts");
    visible.insert(cycle.clone());
    let cycle_graph_files = GraphFiles::from_files(visible.iter().cloned().collect());
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    facts.insert(
        cycle.clone(),
        TsFileFacts {
            symbols: Some(std::sync::Arc::new(FileSymbols {
                exports: vec![
                    Export {
                        name: "other".to_string(),
                        local: None,
                        kind: ExportKind::Function,
                        line: 1,
                        is_type_only: false,
                         is_require: false,
                    },
                    Export {
                        name: "api".to_string(),
                        local: None,
                        kind: ExportKind::ReExport {
                            source: "./cycle.mts".to_string(),
                            imported: "api".to_string(),
                        },
                        line: 2,
                        is_type_only: false,
                         is_require: false,
                    },
                ],
                imports: vec![NamedImport {
                    source: "./missing.mts".to_string(),
                    imported: "*".to_string(),
                    local: "api".to_string(),
                    line: 3,
                    is_type_only: false, is_require: false,
                }],
                ..FileSymbols::default()
            })),
            ..TsFileFacts::default()
        },
    );
    assert_eq!(
        resolve_reexported_namespace_member(
            &cycle,
            "api",
            "alpha",
            EdgeKind::Import,
            ReexportNamespaceInputs {
                facts: &facts,
                resolver: &resolver,
                workspace: &workspace,
                visible_files: &visible,
                graph_files: &cycle_graph_files,
                interner: &crate::codebase::analysis_session::PathInterner::new(),
            },
        ),
        None
    );

    let prefix_only_options = GraphConfigOptions {
        assertion_owners: Vec::new(),
        queue_file_scope: Default::default(),
        route: crate::codebase::config::RouteOptions::default(),
        queue: crate::codebase::config::QueueOptions::default(),
        http_route: crate::codebase::config::HttpRouteOptions::default(),
        http_call: crate::codebase::config::HttpCallOptions {
            backend_prefixes: vec!["/api/".to_string()],
        },
        project_route_globset: None,
        http_client_helpers: Default::default(),
        test_filter: None,
        rewrites: vec![],
        queue_project_factory_names: vec![],
        dotnet_projects: vec![],
        dotnet_solution_errors: vec![],
        swift_packages: vec![],
        swift_toolchain_version: None,
        swift_xcode: Default::default(),
        python_packages: vec![],
        python_correspondence_source_directories: Vec::new(),
        go_build: None,
        go_modules: vec![],
        rust_packages: vec![],
        rails_apps: vec![],
        php_apps: vec![],
        php_framework: None,
        java_packages: vec![],
        kotlin_packages: vec![],
        elixir_apps: vec![],
        dart_packages: vec![],
        queue_enqueues: vec![],
        queue_workers: vec![],
        queue_cluster: None,
        queue_glob_clusters: HashMap::new(),
        trpc_routers: Vec::new(),
        terraform: Default::default(),
        ci: crate::config::v2::schema::CiConfig::default(),
    };
    assert!(collect_symbol_http_route_defs(
        Path::new("/repo"),
        &[],
        &facts,
        Some(&prefix_only_options),
    )
    .is_empty());
    assert!(symbol_http_targets(
        &current,
        &[FunctionCall {
            caller: Some("api".to_string()),
            caller_id: None,
            syntactic_caller: None,
            callee: "fetch".to_string(),
            line: 0,
            offset: 0,
            is_callback: false,
            invocation: InvocationKind::Call,
            target_identity: CallTargetIdentity::Unknown,
            callee_binding_scope: None,
            static_arg: None,
            static_cwd: None,
        }],
        &[(source.clone(), "/api/:id".to_string())],
    )
    .is_empty());
}

#[test]
fn star_reexport_dense_cycle_completes_and_preserves_intermediate_provenance() {
    use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
    use crate::codebase::ts_symbols::{Export, FileSymbols};

    let star = |source: String, line| Export {
        name: "*".to_string(),
        local: None,
        kind: ExportKind::ReExport {
            source,
            imported: "*".to_string(),
        },
        line,
        is_type_only: false,
         is_require: false,
    };
    let make_facts = |exports| TsFileFacts {
        symbols: Some(std::sync::Arc::new(FileSymbols {
            exports,
            ..FileSymbols::default()
        })),
        ..TsFileFacts::default()
    };

    let entry = p("/repo/src/entry.mts");
    let leaf = p("/repo/src/leaf.mts");
    let clique: Vec<PathBuf> = (0..12).map(|i| p(&format!("/repo/src/b{i}.mts"))).collect();
    let mut visible = crate::fx::fx_set();
    visible.extend([entry.clone(), leaf.clone()]);
    visible.extend(clique.iter().cloned());

    let tsconfig = TsConfig {
        dir: p("/repo"),
        paths: vec![],
        paths_dir: p("/repo"),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    let workspace = Default::default();
    let graph_files = GraphFiles::from_files(visible.iter().cloned().collect());
    let interner = crate::codebase::analysis_session::PathInterner::new();
    let mut facts = TsFactMap::new();
    facts.insert(entry.clone(), make_facts(vec![star("./b0.mts".into(), 1)]));
    facts.insert(
        leaf.clone(),
        make_facts(vec![Export {
            name: "fetchOrders".to_string(),
            local: None,
            kind: ExportKind::Function,
            line: 1,
            is_type_only: false,
             is_require: false,
        }]),
    );
    for (idx, file) in clique.iter().enumerate() {
        let mut exports: Vec<_> = (0..clique.len())
            .filter(|&other| other != idx)
            .map(|other| star(format!("./b{other}.mts"), (other + 1) as u32))
            .collect();
        if idx == clique.len() - 1 {
            exports.push(star("./leaf.mts".into(), (clique.len() + 1) as u32));
        }
        facts.insert(file.clone(), make_facts(exports));
    }

    let entry_symbols = facts.get_ts_facts(&entry).unwrap().symbols.as_ref().unwrap();
    let inputs = ExportEdgeInputs {
        path: &entry,
        symbols: entry_symbols,
        facts: &facts,
        resolver: &resolver,
        workspace: &workspace,
        visible_files: &visible,
        graph_files: &graph_files,
        interner: &interner,
    };
    let mut edges = Vec::new();
    let mut provenance = StarReexportProvenance::default();
    collect_star_reexport_edges_with_provenance(&inputs, &mut edges, Some(&mut provenance));

    let entry_symbol = NodeId::symbol_in(&interner, &entry, "fetchOrders");
    assert!(edges.contains(&(
        entry_symbol.clone(),
        NodeId::symbol_in(&interner, &leaf, "fetchOrders"),
        EdgeKind::Import,
    )));
    for barrel in &clique {
        assert!(provenance
            .intermediates
            .contains(&(FileNode::new(interner.intern_path(barrel)), entry_symbol.clone())));
    }

    // DFS source order keeps the first (deeper) star branch ahead of a shallower alias.
    let (mid, deep, alias) = (p("/repo/src/m.mts"), p("/repo/src/d.mts"), p("/repo/src/a.mts"));
    visible.extend([mid.clone(), deep.clone(), alias.clone()]);
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    let graph_files = GraphFiles::from_files(visible.iter().cloned().collect());
    facts.insert(entry.clone(), make_facts(vec![star("./m.mts".into(), 1)]));
    facts.insert(mid, make_facts(vec![star("./d.mts".into(), 1), star("./a.mts".into(), 2)]));
    facts.insert(deep, make_facts(vec![star("./leaf.mts".into(), 1)]));
    let mut aliased = star("./leaf.mts".into(), 1);
    aliased.name = "fetchOrders".into();
    aliased.kind = ExportKind::ReExport { source: "./leaf.mts".into(), imported: "fetchOrders".into() };
    facts.insert(alias.clone(), make_facts(vec![aliased]));
    let entry_symbols = facts.get_ts_facts(&entry).unwrap().symbols.as_ref().unwrap();
    let dfs_inputs = ExportEdgeInputs {
        path: &entry, symbols: entry_symbols, facts: &facts, resolver: &resolver,
        workspace: &workspace, visible_files: &visible, graph_files: &graph_files, interner: &interner,
    };
    let mut dfs_edges = Vec::new();
    let mut dfs_provenance = StarReexportProvenance::default();
    collect_star_reexport_edges_with_provenance(
        &dfs_inputs,
        &mut dfs_edges,
        Some(&mut dfs_provenance),
    );
    assert!(dfs_edges.contains(&(
        entry_symbol.clone(),
        NodeId::symbol_in(&interner, &leaf, "fetchOrders"),
        EdgeKind::Import,
    )));
    assert!(dfs_provenance
        .intermediates
        .contains(&(FileNode::new(interner.intern_path(&alias)), entry_symbol)));
}
