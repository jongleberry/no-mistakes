use super::*;

#[test]
fn module_initialization_excludes_main_guards_but_preserves_direct_calls() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("graph-import-main"));
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &tsconfig,
        GraphBuildPlan {
            calls: true,
            imports: true,
            ..Default::default()
        },
    )
    .unwrap();
    let file = root.join("main.ts");
    let roots = graph.expand_call_roots(&[CallRoot::Module(file.clone())]);
    let sources = graph.call_source_nodes(&roots, CallTraversal::Transitive, None);
    for name in ["plain", "strict", "conjunction", "command", "namedCallback"] {
        assert!(
            !sources.iter().any(
                |node| matches!(node, NodeId::Symbol { symbol, .. } if symbol.as_ref() == name)
            ),
            "{name}"
        );
    }
    for name in ["alternate", "negated", "after", "shared"] {
        assert!(
            sources.iter().any(
                |node| matches!(node, NodeId::Symbol { symbol, .. } if symbol.as_ref() == name)
            ),
            "{name}"
        );
    }
    let callback = graph
        .resolved_call_sites()
        .iter()
        .find(|site| site.source_callee == std::sync::Arc::from("callbackEffect"))
        .unwrap();
    let callback_owner = NodeId::callable(
        &file,
        callback.caller.as_deref().unwrap(),
        callback.caller_id.unwrap(),
    );
    assert!(!sources.contains(&callback_owner));
    for root in [
        CallRoot::File(file.clone()),
        CallRoot::Files {
            files: vec![file.clone()],
        },
    ] {
        let all_sources = graph.expand_call_roots(&[root]);
        for name in ["plain", "strict", "conjunction", "command", "namedCallback"] {
            let site = graph
                .resolved_call_sites()
                .iter()
                .find(|site| {
                    site.file.as_ref() == file.as_path()
                        && site.source_callee == std::sync::Arc::from(name)
                })
                .unwrap();
            assert_eq!(site.caller.as_deref(), Some("<entry-point>"));
            let owner = NodeId::callable(
                &file,
                site.caller.as_deref().unwrap(),
                site.caller_id.unwrap(),
            );
            assert!(all_sources.contains(&owner), "{name}");
            assert!(!sources.contains(&owner), "{name}");
        }
        assert!(all_sources.contains(&callback_owner));
    }
    let direct = graph.expand_call_roots(&[CallRoot::Module(root.join("direct.test.ts"))]);
    let direct_sources = graph.call_source_nodes(&direct, CallTraversal::Transitive, None);
    assert!(direct_sources
        .iter()
        .any(|node| matches!(node, NodeId::Symbol { symbol, .. } if symbol.as_ref() == "command")));
    assert!(graph
        .resolved_call_sites()
        .iter()
        .any(|site| site.source_callee == std::sync::Arc::from("commandEffect")));
}

#[test]
fn role_options_are_scoped_to_one_importer_and_preparation() {
    use crate::codebase::analysis_dataset::AnalysisDataset;
    use crate::codebase::ts_resolver::TsConfigCatalog;
    use std::sync::Arc;

    let root = crate::codebase::ts_resolver::normalize_path(&fixture("role-config-reuse"));
    let mut files = GraphFiles::discover(&root);
    let paths = files.all().to_vec();
    let catalog = Arc::new(TsConfigCatalog::from_visible_covering(
        &root,
        std::slice::from_ref(&root),
        &paths,
    ));
    let dataset = Arc::new(AnalysisDataset::new_observed(&root, None));
    files
        .prepare_role_configs(dataset.clone(), None, &paths, catalog.clone())
        .unwrap();
    let first = root.join("app/use.ts");
    let other = root.join("lib/use.ts");
    let configs = files.role_configs.as_ref().unwrap();
    assert!(files.role_emit_with(&first, false, None).is_none());
    assert!(configs.by_importer.is_empty());
    for _ in 0..2 {
        assert!(files
            .role_emit_with(&first, true, None)
            .unwrap()
            .resolves_json());
        assert!(!files
            .role_emit_with(&other, true, None)
            .unwrap()
            .resolves_json());
    }
    assert_eq!(configs.by_importer.len(), 2);
    // A fresh selection for app/use.ts would still resolve JSON.
    let replacement = files.role_emit_with(&other, true, None).unwrap();
    configs.by_importer.insert(first.clone(), replacement);
    assert!(!files
        .role_emit_with(&first, true, None)
        .unwrap()
        .resolves_json());

    let forced = root.join("lib/tsconfig.json");
    files
        .prepare_role_configs(dataset, Some(&forced), &paths, catalog)
        .unwrap();
    assert!(!files
        .role_emit_with(&first, true, None)
        .unwrap()
        .resolves_json());
    assert!(files.role_configs.as_ref().unwrap().by_importer.is_empty());
}

#[test]
fn role_emit_with_reuses_scoped_resolver_selection_without_reselecting() {
    use crate::codebase::analysis_dataset::AnalysisDataset;
    use crate::codebase::ts_resolver::{ScopedImportResolver, TsConfigCatalog};
    use std::sync::Arc;

    let root = crate::codebase::ts_resolver::normalize_path(&fixture("role-config-reuse"));
    let mut files = GraphFiles::discover(&root);
    let paths = files.all().to_vec();
    let catalog = Arc::new(TsConfigCatalog::from_visible_covering(
        &root,
        std::slice::from_ref(&root),
        &paths,
    ));
    let dataset = Arc::new(AnalysisDataset::new_observed(&root, None));
    files
        .prepare_role_configs(dataset.clone(), None, &paths, catalog.clone())
        .unwrap();
    let first = root.join("app/use.ts");
    let resolver = ScopedImportResolver::new(&catalog, &files);
    let _ = resolver.resolve("@sample/lib", &first);
    assert_eq!(resolver.importer_selection_build_count(), 1);
    assert!(files
        .role_emit_with(&first, true, Some(&resolver))
        .unwrap()
        .resolves_json());
    assert_eq!(resolver.importer_selection_build_count(), 1);
    assert!(files.role_configs.as_ref().unwrap().by_importer.is_empty());

    let other_catalog = Arc::new(TsConfigCatalog::from_visible_covering(
        &root,
        std::slice::from_ref(&root),
        &paths,
    ));
    let other_resolver = ScopedImportResolver::new(&other_catalog, &files);
    assert!(files
        .role_emit_with(&first, true, Some(&other_resolver))
        .unwrap()
        .resolves_json());
    assert_eq!(other_resolver.importer_selection_build_count(), 0);
    assert_eq!(files.role_configs.as_ref().unwrap().by_importer.len(), 1);

    let forced = root.join("lib/tsconfig.json");
    files
        .prepare_role_configs(dataset, Some(&forced), &paths, catalog.clone())
        .unwrap();
    assert!(!files
        .role_emit_with(&first, true, Some(&resolver))
        .unwrap()
        .resolves_json());
    assert!(files.role_configs.as_ref().unwrap().by_importer.is_empty());
}
