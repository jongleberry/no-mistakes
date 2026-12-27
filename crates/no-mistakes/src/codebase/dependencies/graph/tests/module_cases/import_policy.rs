use super::*;

#[test]
fn graph_includes_external_module_and_package_dependency_nodes() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("graph-modules"));
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::all()).unwrap();

    let deps = graph.deps_of(&[NodeId::file(root.join("src/entry.mts"))], None, None);
    assert!(deps.iter().any(|entry| {
        entry.node == NodeId::module("@react/client") && entry.via.contains(&EdgeKind::Import)
    }));
    assert!(deps.iter().any(|entry| {
        entry.node == NodeId::file(root.join("packages/local/src/index.mts"))
            && entry.via.contains(&EdgeKind::WorkspaceImport)
    }));
    assert!(
        !deps
            .iter()
            .any(|entry| entry.node == NodeId::module("@local/pkg"))
    );

    let manifest_deps = graph.deps_of(&[NodeId::file(root.join("package.json"))], None, None);
    assert!(manifest_deps.iter().any(|entry| {
        entry.node == NodeId::module("@react/server")
            && entry.via.contains(&EdgeKind::PackageDependency)
    }));
}

#[test]
fn node_builtin_imports_do_not_create_module_nodes() {
    let interner = PathInterner::new();
    assert_eq!(bare_module_node_in(&interner, "node:path"), None);
    assert_eq!(bare_module_node_in(&interner, "node:fs/promises"), None);
}

#[test]
fn import_fact_kinds_map_to_edge_kinds() {
    let mut import = ExtractedImport {
        specifier: "dep".to_string(),
        kind: ImportKind::Static,
        line: 1,
        function_scope: None,
        function_scope_id: None,
        side_effect_only: false,
        re_export: false,
        runtime_reachable: false,
        mixed_type_and_value: false,
        computed: false,
    };

    assert_eq!(edge_kind_for_import(&import), EdgeKind::Import);
    import.kind = ImportKind::Type;
    assert_eq!(edge_kind_for_import(&import), EdgeKind::TypeImport);
    import.kind = ImportKind::Dynamic;
    assert_eq!(edge_kind_for_import(&import), EdgeKind::DynamicImport);
    import.kind = ImportKind::Require;
    assert_eq!(edge_kind_for_import(&import), EdgeKind::Require);
    import.kind = ImportKind::RequireResolve;
    assert_eq!(edge_kind_for_import(&import), EdgeKind::RequireResolve);
}

#[test]
fn unproven_dynamic_import_is_a_conditional_edge() {
    let import = ExtractedImport {
        specifier: "./target.mts".to_string(),
        kind: ImportKind::Dynamic,
        line: 1,
        function_scope: Some("<anonymous:1>".to_string()),
        function_scope_id: Some(crate::codebase::dependencies::extract::CallableId(10)),
        side_effect_only: false,
        re_export: false,
        runtime_reachable: false,
        mixed_type_and_value: false,
        computed: false,
    };
    let facts = crate::codebase::ts_source::facts::TsFileFacts::default();
    assert_eq!(
        graph_edge_kind_for_extracted_import(&import, &facts, &HashSet::new()),
        Some(EdgeKind::ConditionalDynamicImport)
    );
    let mut reachable = import;
    reachable.runtime_reachable = true;
    assert_eq!(
        graph_edge_kind_for_extracted_import(&reachable, &facts, &HashSet::new()),
        Some(EdgeKind::DynamicImport)
    );
}

#[test]
fn unproven_require_is_a_conditional_edge_and_require_resolve_has_none() {
    let mut import = ExtractedImport {
        specifier: "./target.js".to_string(),
        kind: ImportKind::Require,
        line: 1,
        function_scope: Some("<anonymous:1>".to_string()),
        function_scope_id: Some(crate::codebase::dependencies::extract::CallableId(10)),
        side_effect_only: false,
        re_export: false,
        runtime_reachable: false,
        mixed_type_and_value: false,
        computed: false,
    };
    let facts = crate::codebase::ts_source::facts::TsFileFacts::default();
    let kind = |import: &ExtractedImport| {
        graph_edge_kind_for_extracted_import(import, &facts, &HashSet::new())
    };
    assert_eq!(kind(&import), Some(EdgeKind::ConditionalRequire));
    import.kind = ImportKind::RequireResolve;
    assert_eq!(kind(&import), None);
    import.kind = ImportKind::Require;
    import.runtime_reachable = true;
    assert_eq!(kind(&import), Some(EdgeKind::Require));
}

#[test]
fn computed_import_is_not_a_graph_edge() {
    let import = ExtractedImport {
        specifier: "moduleName".to_string(),
        kind: ImportKind::Dynamic,
        line: 1,
        function_scope: None,
        function_scope_id: None,
        side_effect_only: false,
        re_export: false,
        runtime_reachable: true,
        mixed_type_and_value: false,
        computed: true,
    };
    let facts = crate::codebase::ts_source::facts::TsFileFacts::default();
    assert_eq!(
        graph_edge_kind_for_extracted_import(&import, &facts, &HashSet::new()),
        None
    );
    assert!(!import_is_reachable(&import, &facts, &HashSet::new()));
}

#[test]
fn type_imports_in_exported_symbol_scopes_are_reachable() {
    let import = ExtractedImport {
        specifier: "./target.mts".to_string(),
        kind: ImportKind::Type,
        line: 1,
        function_scope: Some("PublicShape".to_string()),
        function_scope_id: None,
        side_effect_only: false,
        re_export: false,
        runtime_reachable: false,
        mixed_type_and_value: false,
        computed: false,
    };
    let facts = crate::codebase::ts_source::facts::TsFileFacts {
        symbols: Some(std::sync::Arc::new(
            crate::codebase::ts_symbols::FileSymbols {
                exports: vec![crate::codebase::ts_symbols::Export {
                    name: "PublicShape".to_string(),
                    local: None,
                    kind: crate::codebase::ts_symbols::ExportKind::TypeAlias,
                    line: 1,
                    is_type_only: true,
                     is_require: false,
                }],
                imports: vec![],
                ..Default::default()
            },
        )),
        ..Default::default()
    };

    assert!(import_is_reachable(&import, &facts, &HashSet::new()));
}

#[test]
fn unknown_call_reachability_treats_none_as_conservative() {
    let facts = crate::codebase::ts_source::facts::TsFileFacts {
        unknown_calls: vec![crate::codebase::dependencies::extract::UnknownCall {
            caller: None,
            caller_id: None,
            line: 1,
            offset: 0,
            invocation: crate::codebase::dependencies::extract::InvocationKind::Call,
        }],
        ..Default::default()
    };

    assert!(has_reachable_unknown_call(&facts, &HashSet::new()));
}

#[test]
fn unknown_call_reachability_treats_exported_callers_as_conservative() {
    let facts = crate::codebase::ts_source::facts::TsFileFacts {
        exported_functions: vec!["exported".to_string()],
        unknown_calls: vec![crate::codebase::dependencies::extract::UnknownCall {
            caller: Some("exported".to_string()),
            caller_id: None,
            line: 1,
            offset: 0,
            invocation: crate::codebase::dependencies::extract::InvocationKind::Call,
        }],
        ..Default::default()
    };

    assert!(has_reachable_unknown_call(&facts, &HashSet::new()));
}

#[test]
fn pkg_name_scoped_no_subpath() {
    assert_eq!(package_name_from_spec("@x/api"), "@x/api");
}

#[test]
fn pkg_name_scoped_with_subpath() {
    assert_eq!(package_name_from_spec("@x/api/utils"), "@x/api");
}

#[test]
fn pkg_name_unscoped_no_subpath() {
    assert_eq!(package_name_from_spec("lodash"), "lodash");
}

#[test]
fn pkg_name_unscoped_with_subpath() {
    assert_eq!(package_name_from_spec("lodash/merge"), "lodash");
}

#[test]
fn import_meta_glob_uses_visible_files_and_preserves_load_kind() {
    let fixture = crate::test_support::materialize_saved_fixture(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/import-meta-glob"),
    );
    let root = fixture.path();
    let tsconfig = TsConfig {
        dir: root.to_owned(),
        paths: vec![],
        paths_dir: root.to_owned(),
        base_url: None,
    };
    let graph = build_graph(root, &tsconfig);
    let dependencies = |file: &str| graph.deps_of(&[NodeId::file(root.join(file))], None, None);
    for (file, kind) in [
        ("lazy.ts", EdgeKind::ConditionalDynamicImport),
        ("eager.ts", EdgeKind::Import),
    ] {
        let deps = dependencies(file);
        assert!(deps.iter().any(|entry| {
            entry.node == NodeId::file(root.join("routes/public.ts")) && entry.via.contains(&kind)
        }));
        assert!(
            !deps
                .iter()
                .any(|entry| { entry.node == NodeId::file(root.join("routes/private.ts")) })
        );
    }
    let has_edge = |file, target: &str| {
        dependencies(file)
            .iter()
            .any(|entry| entry.node == NodeId::file(root.join(target)))
    };
    for target in ["routes/.hidden.ts", "routes/.nested/page.ts"] {
        assert!(!has_edge("ordinary.ts", target));
        assert!(has_edge("all.ts", target));
    }
    assert!(has_edge("explicit.ts", "routes/.nested/page.ts"));
    assert!(has_edge("explicit.ts", "routes/.hidden.ts"));
    assert!(has_edge("recursive.ts", "routes/.nested/page.ts"));
    assert!(has_edge("rootHidden.ts", "routes/.hidden.ts"));
    assert!(!has_edge("rootHidden.ts", "routes/.nested/page.ts"));
    assert!(has_edge("ordinary.ts", "routes/public.ts"));
    assert!(has_edge("based.ts", "routes/public.ts"));
    assert!(!has_edge("based.ts", "routes/private.ts"));
    assert!(!has_edge("based.ts", "lazy.ts"));
    assert!(!has_edge("based.ts", "routes/.hidden.ts"));
    for importer in [
        "apps/web/src/rooted.ts",
        "apps/web/src/index.ts",
        "apps/web/src/lib/relative.ts",
    ] {
        let deps = dependencies(importer);
        assert!(
            deps.iter()
                .any(|entry| entry.node == NodeId::file(root.join("apps/web/src/routes/a.ts")))
        );
        assert!(
            !deps
                .iter()
                .any(|entry| entry.node == NodeId::file(root.join("src/routes/a.ts")))
        );
    }
    assert!(
        !dependencies("apps/web/src/index.ts").iter().any(|entry| {
            entry.node == NodeId::file(root.join("apps/web/src/routes/private.ts"))
        })
    );
    assert!(
        dependencies("unknown.ts")
            .iter()
            .all(|entry| entry.node.as_file().is_none())
    );
}

#[test]
fn import_meta_glob_expands_tsconfig_aliases_and_skips_unknown_aliases() {
    let fixture = crate::test_support::materialize_saved_fixture(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/import-meta-glob-alias"),
    );
    let root = fixture.path();
    let tsconfig =
        crate::codebase::ts_resolver::load_tsconfig(&root.join("tsconfig.json")).unwrap();
    let graph = build_graph(root, &tsconfig);
    let dependencies = |file: &str| graph.deps_of(&[NodeId::file(root.join(file))], None, None);

    let alias_deps = dependencies("src/alias.ts");
    assert!(alias_deps.iter().any(|entry| {
        entry.node == NodeId::file(root.join("src/routes/public.ts"))
            && entry.via.contains(&EdgeKind::Import)
    }));
    assert!(!alias_deps
        .iter()
        .any(|entry| entry.node == NodeId::file(root.join("src/routes/private.ts"))));

    let base_deps = dependencies("src/alias-base.ts");
    assert!(base_deps.iter().any(|entry| {
        entry.node == NodeId::file(root.join("src/routes/public.ts"))
            && entry.via.contains(&EdgeKind::ConditionalDynamicImport)
    }));
    assert!(!base_deps
        .iter()
        .any(|entry| entry.node == NodeId::file(root.join("src/routes/private.ts"))));

    assert!(dependencies("src/unknown-alias.ts").is_empty());
}

#[test]
fn awaited_imports_respect_initialization_and_shadow_external_namespaces() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("awaited-import-scope"));
    let config = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &config,
        GraphBuildPlan {
            calls: true,
            ..Default::default()
        },
    )
    .unwrap();
    let sites = graph.call_sites_in_file(&root.join("consumer.ts"));
    let exports: Vec<_> = sites
        .iter()
        .filter_map(|site| match &site.target {
            ResolvedCallTarget::ModuleExport { specifier, export_path, .. } => {
                Some((site.line, specifier.as_str(), export_path.as_str()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        exports,
        [(10, "./source", "shade"), (21, "node:fs", "promises.readFile")],
        "{sites:?}"
    );
}
