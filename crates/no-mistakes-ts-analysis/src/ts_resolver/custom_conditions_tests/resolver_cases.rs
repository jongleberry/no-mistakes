use super::*;
use crate::workspace_resolution::WorkspaceLoadKind;
use no_mistakes_ts_facts::extract::ImportKind;

#[test]
fn import_resolver_custom_conditions_keep_raw_cache_and_separate_classifications() {
    let root = fixture_root();
    let workspace = reef_workspace(&root);
    let visible: crate::fx::PathSet = fixture_visible(&root).into_iter().collect();
    let loaded = load_tsconfig_with_options(&fixture_path(&root, "tsconfig.json"), None).unwrap();
    let importer = fixture_path(&root, "reader.cts");
    let shared_cache = ImportResolutionCache::default();

    let with_dev = ImportResolver::new(&loaded.config)
        .with_visible(&visible)
        .with_custom_conditions(&loaded.custom_conditions);
    assert_eq!(
        with_dev.resolve("./tide.ts", &importer),
        Some(fixture_path(&root, "tide.ts"))
    );
    let cached_len = with_dev.cache_len();
    let with_same = with_dev.with_custom_conditions(&["development".to_owned()]);
    assert_eq!(with_same.cache_len(), cached_len);
    assert_eq!(
        ImportResolverFacade::custom_conditions(&with_same, &importer),
        ["development"]
    );

    let without_conditions = ImportResolver::new(&loaded.config).with_visible(&visible);
    let dev_class = with_same.classify_with_cache(
        "reef/tide",
        &importer,
        &workspace,
        &visible,
        ImportKind::Static,
        Some(&shared_cache),
    );
    let plain_class = without_conditions.classify_with_cache(
        "reef/tide",
        &importer,
        &workspace,
        &visible,
        ImportKind::Static,
        Some(&shared_cache),
    );
    assert_eq!(
        dev_class.workspace_path(),
        Some(fixture_path(&root, "tide.ts").as_path())
    );
    assert_eq!(plain_class.workspace_path(), None);
    assert_eq!(shared_cache.classification_count(), 2);

    let mut visible_without_alpha = visible.clone();
    visible_without_alpha.remove(&fixture_path(&root, "alpha.ts"));
    let mut visited_without = Vec::new();
    without_conditions.visit_unresolved_candidates(
        "reef/only-alpha",
        &importer,
        &workspace,
        &visible_without_alpha,
        (ImportKind::Static, &[]),
        |path| visited_without.push(normalize_path(path)),
    );
    assert!(visited_without.is_empty(), "{visited_without:?}");

    let mut visited_with_alpha = Vec::new();
    let with_alpha = ImportResolver::new(&loaded.config)
        .with_visible(&visible_without_alpha)
        .with_custom_conditions(&["alpha".to_owned()]);
    with_alpha.visit_unresolved_candidates(
        "reef/only-alpha",
        &importer,
        &workspace,
        &visible_without_alpha,
        (ImportKind::Static, &[]),
        |path| visited_with_alpha.push(normalize_path(path)),
    );
    assert!(
        visited_with_alpha.contains(&fixture_path(&root, "alpha.ts")),
        "{visited_with_alpha:?}"
    );

    assert!(workspace.imports_external_package_with_conditions(
        "#beacon",
        &importer,
        WorkspaceLoadKind::Require,
        &["development".to_owned()],
    ));
    assert!(!workspace.imports_external_package_with_conditions(
        "#beacon",
        &importer,
        WorkspaceLoadKind::Require,
        &[],
    ));
}

#[test]
fn catalog_and_owned_resolver_gate_custom_conditions_by_resolution_mode() {
    let root = fixture_root();
    let workspace = reef_workspace(&root);
    let visible = fixture_visible(&root);
    let visible_set: crate::fx::PathSet = visible.iter().cloned().collect();
    let candidate_roots: Vec<PathBuf> = [
        ".",
        "inherited",
        "replaced",
        "cleared-null",
        "cleared-empty",
        "extends-array-clear",
        "order",
        "mode-node16",
        "mode-node10",
        "mode-classic",
        "mode-implicit-amd",
        "mode-implicit-bundler",
        "mode-downgraded",
    ]
    .into_iter()
    .map(|rel| normalize_path(&fixture_path(&root, rel)))
    .collect();
    let catalog = TsConfigCatalog::from_visible(&root, &candidate_roots, &visible);
    let scoped = ScopedImportResolver::from_visible(&catalog, &visible_set);

    for (file, expected) in [
        ("inherited/entry.ts", &["alpha"][..]),
        ("replaced/entry.ts", &["beta"][..]),
        ("cleared-null/entry.ts", &[][..]),
        ("cleared-empty/entry.ts", &[][..]),
        ("extends-array-clear/entry.ts", &[][..]),
        ("order/entry.ts", &["beta", "alpha"][..]),
        ("mode-node16/entry.ts", &["alpha"][..]),
        ("mode-node10/entry.ts", &[][..]),
        ("mode-classic/entry.ts", &[][..]),
        ("mode-implicit-amd/entry.ts", &[][..]),
        ("mode-implicit-bundler/entry.ts", &["alpha"][..]),
        ("mode-downgraded/entry.ts", &[][..]),
    ] {
        let importer = fixture_path(&root, file);
        let actual: Vec<&str> = scoped
            .custom_conditions(&importer)
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(actual.as_slice(), expected, "{file}");
        let index = catalog.resolver_scope_index_for(&importer);
        let owned = catalog.owned_resolver_at(index);
        let owned_actual: Vec<&str> = owned
            .custom_conditions()
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(owned_actual.as_slice(), expected, "owned {file}");
    }

    let forced_alpha = TsConfigCatalog::forced(
        &root,
        load_tsconfig(&fixture_path(&root, "base-alpha.json")).unwrap(),
        Some(fixture_path(&root, "base-alpha.json")),
    );
    let forced_node10 = TsConfigCatalog::forced(
        &root,
        load_tsconfig(&fixture_path(&root, "mode-node10/tsconfig.json")).unwrap(),
        Some(fixture_path(&root, "mode-node10/tsconfig.json")),
    );
    let legacy_alpha = ProjectImportResolver::Legacy(
        ImportResolver::new(forced_alpha.fixed_config().unwrap())
            .with_custom_conditions(&["alpha".to_owned()]),
    );
    assert_eq!(
        legacy_alpha.custom_conditions(&fixture_path(&root, "mode-node10/entry.ts")),
        ["alpha"]
    );
    assert_eq!(
        ScopedImportResolver::unbounded(&forced_alpha)
            .custom_conditions(&fixture_path(&root, "mode-node10/entry.ts")),
        ["alpha"]
    );
    assert!(ScopedImportResolver::unbounded(&forced_node10)
        .custom_conditions(&fixture_path(&root, "mode-node10/entry.ts"))
        .is_empty());

    let resolved = scoped.classify_import(
        "reef/only-alpha",
        &fixture_path(&root, "mode-node10/entry.ts"),
        &workspace,
        &visible_set,
        ImportKind::Static,
    );
    assert_eq!(resolved.workspace_path(), None);

    let fallback = scoped.classify_import(
        "reef/order-ab",
        &fixture_path(&root, "mode-node10/entry.ts"),
        &workspace,
        &visible_set,
        ImportKind::Static,
    );
    assert_eq!(
        fallback.workspace_path(),
        Some(fixture_path(&root, "fallback.ts").as_path())
    );
}
