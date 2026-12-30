use super::*;
use crate::codebase::ts_source::facts::{TsFactMap, TsFileFacts};
use crate::codebase::ts_symbols::{Export, FileSymbols, NamedImport};

#[test]
fn workspace_paths_preserve_runtime_and_non_runtime_edge_kinds() {
    let current = p("/repo/packages/app/src/current.mts");
    let asset = p("/repo/packages/app/src/data.json");
    let target = p("/repo/packages/core/src/index.mts");
    let visible: crate::fx::PathSet = [current.clone(), asset.clone(), target.clone()]
        .into_iter()
        .collect();
    let graph_files = GraphFiles::from_files(visible.iter().cloned().collect());
    let tsconfig = TsConfig {
        dir: p("/repo/packages/app"),
        paths: vec![],
        paths_dir: p("/repo/packages/app"),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    let workspace = crate::codebase::workspaces::IndexedWorkspaceMap::from_packages(vec![
        crate::codebase::workspaces::WorkspacePackage {
            name: "@fixture/core".to_string(),
            dir: p("/repo/packages/core"),
            entry: Some(target.clone()),
            exports: None,
            imports: None,
        },
    ]);

    let facts = TsFactMap::from([(
        target.clone(),
        TsFileFacts {
            symbols: Some(std::sync::Arc::new(FileSymbols {
                exports: vec![Export {
                    name: "Shape".to_string(),
                    local: None,
                    kind: ExportKind::TypeAlias,
                    line: 1,
                    is_type_only: true,
                    is_require: false,
                }],
                imports: vec![],
                ..Default::default()
            })),
            ..TsFileFacts::default()
        },
    )]);
    let symbols = FileSymbols::default();
    let export_inputs = ExportEdgeInputs {
        path: &current,
        symbols: &symbols,
        facts: &facts,
        resolver: &resolver,
        workspace: &workspace,
        visible_files: &visible,
        graph_files: &graph_files,
        interner: &crate::codebase::analysis_session::PathInterner::new(),
    };
    let exports = [
        ("core", "*", EdgeKind::WorkspaceImport),
        ("Shape", "Shape", EdgeKind::WorkspaceTypeImport),
    ];
    let mut edges = Vec::new();
    for (name, imported, _) in exports {
        collect_direct_reexport_edge(
            &export_inputs,
            &Export {
                name: name.to_string(),
                local: None,
                kind: ExportKind::ReExport {
                    source: "@fixture/core".to_string(),
                    imported: imported.to_string(),
                },
                line: 1,
                is_type_only: false,
                is_require: false,
            },
            name,
            &mut edges,
            &crate::codebase::analysis_session::PathInterner::new(),
        );
    }
    assert_eq!(edges.len(), 2);
    assert_eq!(edges[0].2, EdgeKind::WorkspaceImport);
    assert_eq!(edges[1].2, EdgeKind::WorkspaceTypeImport);
    assert_eq!(
        edges[0].1,
        NodeId::file(target.clone()),
        "star re-exports target the workspace file"
    );
    assert_eq!(
        edges[1].1,
        NodeId::symbol(target.clone(), "Shape"),
        "named re-exports target the workspace symbol"
    );

    assert_eq!(
        import_target_with_graph_files(
            "./data.json",
            ImportKind::Type,
            &current,
            &resolver,
            &workspace,
            &graph_files,
            &crate::codebase::analysis_session::PathInterner::new()
        ),
        None,
        "type-only asset imports do not create runtime edges"
    );
    assert_eq!(
        import_target_with_graph_files(
            "./data.json",
            ImportKind::RequireResolve,
            &current,
            &resolver,
            &workspace,
            &graph_files,
            &crate::codebase::analysis_session::PathInterner::new()
        ),
        Some((NodeId::file(asset), EdgeKind::RequireResolve))
    );
    for (kind, expected) in [
        (ImportKind::Type, EdgeKind::WorkspaceTypeImport),
        (ImportKind::RequireResolve, EdgeKind::RequireResolve),
    ] {
        assert_eq!(
            import_target_with_graph_files(
                "@fixture/core",
                kind,
                &current,
                &resolver,
                &workspace,
                &graph_files,
                &crate::codebase::analysis_session::PathInterner::new()
            ),
            Some((NodeId::file(target.clone()), expected))
        );
    }

    let imports = [(1, ImportKind::Type), (2, ImportKind::RequireResolve)]
        .into_iter()
        .map(|(line, kind)| ExtractedImport {
            specifier: "@fixture/core".to_string(),
            kind,
            line,
            function_scope: None,
            function_scope_id: None,
            side_effect_only: false,
            re_export: false,
            runtime_reachable: false,
            mixed_type_and_value: false,
            computed: false,
        })
        .collect();
    let lazy_neighbors = import_neighbors_from_facts(
        &current,
        &TsFileFacts {
            imports,
            ..TsFileFacts::default()
        },
        &resolver,
        &workspace,
        ImportNeighborVisibility::new(&graph_files, None),
        None,
        &crate::codebase::analysis_session::PathInterner::new(),
    );
    assert_eq!(
        lazy_neighbors,
        vec![
            (
                NodeId::file(target.clone()),
                EdgeKind::RequireResolve,
                ImportRoles::RUNTIME
            ),
            (
                NodeId::file(target),
                EdgeKind::WorkspaceTypeImport,
                ImportRoles::COMPILER
            ),
        ]
    );
}

#[test]
fn type_imports_preserve_conditional_types_targets_in_symbol_resolution() {
    let current = p("/repo/packages/app/src/current.mts");
    let runtime_target = p("/repo/packages/core/src/runtime.ts");
    let type_target = p("/repo/packages/core/src/types.ts");
    let barrel = p("/repo/packages/app/src/barrel.ts");
    let visible: crate::fx::PathSet = [
        current.clone(),
        barrel.clone(),
        runtime_target.clone(),
        type_target.clone(),
    ]
    .into_iter()
    .collect();
    let graph_files = GraphFiles::from_files(visible.iter().cloned().collect());
    let tsconfig = TsConfig {
        dir: p("/repo/packages/app"),
        paths: vec![],
        paths_dir: p("/repo/packages/app"),
        base_url: None,
    };
    let resolver = ImportResolver::new(&tsconfig).with_visible(&visible);
    let workspace = crate::codebase::workspaces::IndexedWorkspaceMap::from_packages(vec![
        crate::codebase::workspaces::WorkspacePackage {
            name: "@fixture/core".to_string(),
            dir: p("/repo/packages/core"),
            entry: Some(runtime_target.clone()),
            exports: Some(serde_json::json!({
                ".": {
                    "import": {
                        "types": "./src/types.ts",
                        "default": "./src/runtime.ts"
                    },
                    "default": "./src/runtime.ts",
                    "require": "./src/runtime.cjs"
                }
            })),
            imports: None,
        },
    ]);
    let symbols = FileSymbols {
        exports: vec![],
        imports: vec![
            NamedImport {
                source: "@fixture/core".to_string(),
                imported: "runtimeValue".to_string(),
                local: "runtimeValue".to_string(),
                line: 1,
                is_type_only: false,
                is_require: false,
            },
            NamedImport {
                source: "@fixture/core".to_string(),
                imported: "*".to_string(),
                local: "typesNs".to_string(),
                line: 2,
                is_type_only: true,
                is_require: false,
            },
        ],
        ..Default::default()
    };
    let interner = crate::codebase::analysis_session::PathInterner::new();
    let imported = imported_symbol_map(
        &current,
        &symbols,
        &resolver,
        &workspace,
        &visible,
        &graph_files,
        &interner,
    );
    assert_eq!(
        target_node(imported.get("runtimeValue").unwrap(), &interner),
        (
            NodeId::symbol(type_target.clone(), "runtimeValue"),
            EdgeKind::WorkspaceImport
        )
    );
    let namespaces = namespace_import_map(
        &current,
        &symbols,
        &resolver,
        &workspace,
        &visible,
        &graph_files,
        &interner,
    );
    assert_eq!(
        namespace_target_node(namespaces.get("typesNs").unwrap(), "Draft", &interner),
        (
            NodeId::symbol(type_target.clone(), "Draft"),
            EdgeKind::WorkspaceTypeImport
        )
    );

    let mut facts = TsFactMap::new();
    facts.insert(
        barrel.clone(),
        TsFileFacts {
            symbols: Some(std::sync::Arc::new(FileSymbols {
                exports: vec![Export {
                    name: "core".to_string(),
                    local: None,
                    kind: ExportKind::ReExport {
                        source: "@fixture/core".to_string(),
                        imported: "*".to_string(),
                    },
                    line: 1,
                    is_type_only: true,
                    is_require: false,
                }],
                imports: vec![],
                ..Default::default()
            })),
            ..TsFileFacts::default()
        },
    );
    let export_inputs = ExportEdgeInputs {
        path: &current,
        symbols: &symbols,
        facts: &facts,
        resolver: &resolver,
        workspace: &workspace,
        visible_files: &visible,
        graph_files: &graph_files,
        interner: &interner,
    };
    assert_eq!(
        selector_target(&export_inputs, "@fixture/core", ImportKind::Static),
        Some(type_target.clone())
    );
    assert_eq!(
        selector_target(&export_inputs, "@fixture/core", ImportKind::Type),
        Some(type_target.clone())
    );

    let reexport = Export {
        name: "Draft".to_string(),
        local: None,
        kind: ExportKind::ReExport {
            source: "@fixture/core".to_string(),
            imported: "Draft".to_string(),
        },
        line: 3,
        is_type_only: true,
        is_require: false,
    };
    let mut edges = Vec::new();
    collect_direct_reexport_edge(&export_inputs, &reexport, "Draft", &mut edges, &interner);
    assert_eq!(
        edges,
        vec![(
            NodeId::symbol_in(&interner, &current, "Draft"),
            NodeId::symbol_in(&interner, &type_target, "Draft"),
            EdgeKind::WorkspaceTypeImport
        )]
    );
    assert_eq!(
        resolve_star_source(&export_inputs, &current, "@fixture/core", &reexport),
        Some((type_target.clone(), EdgeKind::WorkspaceTypeImport))
    );
    assert_eq!(
        resolve_reexported_namespace_member(
            &barrel,
            "core",
            "Draft",
            EdgeKind::WorkspaceTypeImport,
            ReexportNamespaceInputs {
                facts: &facts,
                resolver: &resolver,
                workspace: &workspace,
                visible_files: &visible,
                graph_files: &graph_files,
                interner: &interner,
            },
        ),
        Some((
            NodeId::symbol_in(&interner, &type_target, "Draft"),
            EdgeKind::WorkspaceTypeImport
        ))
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
        let reader = NodeId::file(root.join(consumer));
        let edges = graph.dependencies_of_node(&reader).unwrap();
        for barrel in ["classic.ts", "modern.ts"] {
            let symbol = NodeId::symbol(root.join(barrel), "draw");
            assert_eq!(
                edges.contains(&(symbol, EdgeKind::SymbolImport)),
                barrel == expected,
                "{consumer} -> {barrel}"
            );
        }
    }
}
