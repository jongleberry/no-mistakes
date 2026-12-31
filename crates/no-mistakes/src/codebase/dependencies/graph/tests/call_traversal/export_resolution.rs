use super::*;

#[test]
fn call_export_resolution_keeps_missing_facts_and_nonvisible_stars_unknown() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("call-traversal"));
    let source = root.join("src/empty-star-barrel.mts");
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph_files = GraphFiles::from_files(vec![source.clone()]);
    let inputs = call_resolution_inputs(&root, &tsconfig, &graph_files);
    let resolver = ImportResolver::new(&tsconfig);

    let missing_facts = TsFactMap::new();
    let indexes = CallableResolutionIndexes::default();
    assert!(matches!(
        resolve_exported_callable(
            &inputs,
            &missing_facts,
            &resolver,
            &source,
            "missing",
            &indexes,
            &mut ExportResolutionTrace::default(),
        ),
        ExportedCallableResolution::Unknown
    ));
    assert!(matches!(
        indexes
            .exports
            .get(&(source.clone(), "missing".to_string()))
            .as_deref(),
        Some(ExportedCallableResolution::Unknown)
    ));

    let star_facts = TsFactMap::from([(
        source.clone(),
        TsFileFacts {
            star_reexport_specifiers: vec!["./empty-star-source.mts".to_string()],
            ..TsFileFacts::default()
        },
    )]);
    assert!(matches!(
        resolve_exported_callable(
            &inputs,
            &star_facts,
            &resolver,
            &source,
            "missing",
            &CallableResolutionIndexes::default(),
            &mut ExportResolutionTrace::default(),
        ),
        ExportedCallableResolution::Unknown
    ));
}

#[test]
fn call_export_resolution_deduplicates_external_stars_without_selecting_collisions() {
    let (root, graph) = call_fixture_graph();
    let consumer = root.join("src/external-star-identities-consumer.mts");
    let sites = graph.call_sites_in_file(&consumer);
    let same = sites
        .iter()
        .find(|site| site.source_callee == std::sync::Arc::from("sameOrigin"))
        .unwrap();
    assert!(
        matches!(&same.target, ResolvedCallTarget::ModuleExport {
            specifier,
            export_path,
            repository_target: None,
            callable_id: None,
        } if specifier.as_ref() == "vitest" && export_path.as_ref() == "mock"),
        "duplicate star paths must retain the one canonical external export: {same:#?}"
    );
    assert!(same.target_node.is_none(), "{same:#?}");
    for callee in [
        "distinctModules",
        "distinctNames",
        "localCollision",
        "unresolvedStar",
    ] {
        let site = sites
            .iter()
            .find(|site| site.source_callee == std::sync::Arc::from(callee))
            .unwrap_or_else(|| panic!("missing {callee}: {sites:#?}"));
        assert_eq!(
            site.target,
            ResolvedCallTarget::Unknown,
            "{callee}: {site:#?}"
        );
        assert!(site.target_node.is_none(), "{callee}: {site:#?}");
    }
}

#[test]
fn module_export_selectors_require_exact_cached_targets() {
    let (root, mut graph) = call_fixture_graph();
    let source = root.join("src/aliases.mts");
    let site = graph.call_sites_in_file(&source).iter()
        .find(|site| site.source_callee == std::sync::Arc::from("first")).unwrap().clone();
    let provider = root.join("src/alias-target.mts");
    let module = "configured-alias";
    let export = "importedTarget";
    graph.module_files.entry(module.into()).or_default().insert(provider.clone());
    if let Some(exports) = graph.callable_export_resolutions.get_mut(provider.as_path()) {
        exports.remove(export);
    }
    assert!(!graph.matches_module_export(module, export, &site));
    graph.callable_export_resolutions
        .entry(Arc::from(provider.as_path()))
        .or_default()
        .insert(
            Arc::from(export),
            ExportedCallableResolution::Callable(provider, "differentTarget".into(), None),
        );
    assert!(!graph.matches_module_export(module, export, &site));
}

#[test]
fn namespace_reexport_handles_cycles_named_relays_and_external_namespaces() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture("call-traversal"));
    let a = root.join("src/empty-star-barrel.mts");
    let b = root.join("src/empty-star-source.mts");
    let ext = root.join("src/aliases.mts");
    let relay = root.join("src/alias-target.mts");
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph_files = GraphFiles::from_files(vec![a.clone(), b.clone(), ext.clone(), relay.clone()]);
    let inputs = call_resolution_inputs(&root, &tsconfig, &graph_files);
    let resolver = ImportResolver::new(&tsconfig);

    let facts = TsFactMap::from([
        (
            a.clone(),
            TsFileFacts {
                star_reexport_specifiers: vec!["./empty-star-source.mts".to_string()],
                ..TsFileFacts::default()
            },
        ),
        (
            b.clone(),
            TsFileFacts {
                star_reexport_specifiers: vec!["./empty-star-barrel.mts".to_string()],
                ..TsFileFacts::default()
            },
        ),
        (
            ext.clone(),
            TsFileFacts {
                exported_bindings: vec![crate::codebase::dependencies::extract::ExportedBinding {
                    specifier: Some("external-pkg".to_string()),
                    local: "*".to_string(),
                    exported: "ns".to_string(),
                }],
                ..TsFileFacts::default()
            },
        ),
        (
            relay.clone(),
            TsFileFacts {
                exported_bindings: vec![crate::codebase::dependencies::extract::ExportedBinding {
                    specifier: Some("./aliases.mts".to_string()),
                    local: "ns".to_string(),
                    exported: "relayed".to_string(),
                }],
                ..TsFileFacts::default()
            },
        ),
    ]);

    let indexes = CallableResolutionIndexes::default();
    assert!(matches!(
        resolve_exported_callable(
            &inputs,
            &facts,
            &resolver,
            &a,
            "ns.run",
            &indexes,
            &mut ExportResolutionTrace::default(),
        ),
        ExportedCallableResolution::Absent
    ));
    assert!(matches!(
        resolve_exported_callable(
            &inputs,
            &facts,
            &resolver,
            &ext,
            "ns.run",
            &indexes,
            &mut ExportResolutionTrace::default(),
        ),
        ExportedCallableResolution::ExternalModuleExport(spec, name)
            if spec == "external-pkg" && name == "run"
    ));
    assert!(matches!(
        resolve_exported_callable(
            &inputs,
            &facts,
            &resolver,
            &relay,
            "relayed.run",
            &indexes,
            &mut ExportResolutionTrace::default(),
        ),
        ExportedCallableResolution::ExternalModuleExport(spec, name)
            if spec == "external-pkg" && name == "run"
    ));
    assert!(matches!(
        resolve_exported_callable(
            &inputs,
            &facts,
            &resolver,
            &relay,
            "relayed.a.b",
            &indexes,
            &mut ExportResolutionTrace::default(),
        ),
        ExportedCallableResolution::Absent
    ));
}

#[test]
fn namespace_reexport_handles_local_import_aliases_missing_targets_and_star_errors() {
    use crate::codebase::dependencies::extract::{ExportedBinding, ImportedBinding, ImportedBindingKind};

    let root = crate::codebase::ts_resolver::normalize_path(&fixture("call-traversal"));
    let barrel = root.join("src/empty-star-barrel.mts");
    let source = root.join("src/empty-star-source.mts");
    let aliases = root.join("src/aliases.mts");
    let target = root.join("src/alias-target.mts");
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph_files = GraphFiles::from_files(vec![barrel.clone(), source.clone(), aliases.clone()]);
    let inputs = call_resolution_inputs(&root, &tsconfig, &graph_files);
    let resolver = ImportResolver::new(&tsconfig);

    let facts = TsFactMap::from([
        (
            barrel.clone(),
            TsFileFacts {
                imported_bindings: vec![
                    ImportedBinding {
                        specifier: "./aliases.mts".into(),
                        imported: "*".into(),
                        local: "localNs".into(),
                        kind: ImportedBindingKind::Namespace,
                        is_type_only: false,
                    },
                    ImportedBinding {
                        specifier: "external-pkg".into(),
                        imported: "*".into(),
                        local: "extNs".into(),
                        kind: ImportedBindingKind::Namespace,
                        is_type_only: false,
                    },
                    ImportedBinding {
                        specifier: "./aliases.mts".into(),
                        imported: "relayed".into(),
                        local: "picked".into(),
                        kind: ImportedBindingKind::Named,
                        is_type_only: false,
                    },
                ],
                exported_bindings: vec![
                    ExportedBinding { specifier: None, local: "localNs".into(), exported: "localNs".into() },
                    ExportedBinding { specifier: None, local: "extNs".into(), exported: "extNs".into() },
                    ExportedBinding { specifier: None, local: "picked".into(), exported: "picked".into() },
                    ExportedBinding { specifier: Some("./missing.mts".into()), local: "x".into(), exported: "badSpec".into() },
                ],
                star_reexport_specifiers: vec!["./empty-star-source.mts".into()],
                ..TsFileFacts::default()
            },
        ),
        (
            source.clone(),
            TsFileFacts {
                star_reexport_specifiers: vec!["./missing.mts".into()],
                ..TsFileFacts::default()
            },
        ),
        (
            aliases.clone(),
            TsFileFacts {
                exported_functions: vec!["val".into()],
                exported_bindings: vec![
                    ExportedBinding { specifier: Some("external-pkg".into()), local: "*".into(), exported: "relayed".into() },
                    ExportedBinding { specifier: None, local: "val".into(), exported: "val".into() },
                ],
                ..TsFileFacts::default()
            },
        ),
    ]);

    let indexes = CallableResolutionIndexes::default();
    assert!(matches!(
        resolve_exported_callable(&inputs, &facts, &resolver, &barrel, "localNs.run", &indexes, &mut ExportResolutionTrace::default()),
        ExportedCallableResolution::Absent
    ));
    assert!(matches!(
        resolve_exported_callable(&inputs, &facts, &resolver, &barrel, "extNs.run", &indexes, &mut ExportResolutionTrace::default()),
        ExportedCallableResolution::ExternalModuleExport(spec, name) if spec == "external-pkg" && name == "run"
    ));
    assert!(matches!(
        resolve_exported_callable(&inputs, &facts, &resolver, &barrel, "picked.run", &indexes, &mut ExportResolutionTrace::default()),
        ExportedCallableResolution::ExternalModuleExport(spec, name) if spec == "external-pkg" && name == "run"
    ));
    assert!(matches!(
        resolve_exported_callable(&inputs, &facts, &resolver, &barrel, "badSpec.run", &indexes, &mut ExportResolutionTrace::default()),
        ExportedCallableResolution::Unknown
    ));
    assert!(matches!(
        resolve_exported_callable(&inputs, &facts, &resolver, &barrel, "default.run", &indexes, &mut ExportResolutionTrace::default()),
        ExportedCallableResolution::Absent
    ));
    assert!(matches!(
        resolve_exported_callable(&inputs, &facts, &resolver, &barrel, "starMissing.run", &indexes, &mut ExportResolutionTrace::default()),
        ExportedCallableResolution::Unknown
    ));
    assert!(matches!(
        resolve_exported_callable(&inputs, &facts, &resolver, &target, "missing.run", &indexes, &mut ExportResolutionTrace::default()),
        ExportedCallableResolution::Unknown
    ));

    let value_indexes = indexes.for_value_imports();
    assert!(matches!(
        resolve_exported_callable(&inputs, &facts, &resolver, &aliases, "val.run", &value_indexes, &mut ExportResolutionTrace::default()),
        ExportedCallableResolution::Absent
    ));
}
