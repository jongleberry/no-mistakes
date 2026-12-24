use super::unit_tests::{trailing_directory_include_tsconfig_fixture, workspace_tsconfig_fixture};
use super::*;

#[test]
fn covering_catalog_indexes_scan_only_configs_by_owning_directory() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/tsconfig/nested-discovery/shadowed-alias"),
    );
    let root_config = root.join("tsconfig.json");
    let nested_dir = root.join("feature");
    let nested_config = nested_dir.join("tsconfig.json");
    let importer = nested_dir.join("importer.ts");
    let visible = vec![
        root_config.clone(),
        nested_config.clone(),
        importer.clone(),
        nested_dir.join("local.ts"),
        root.join("src/root.ts"),
    ];
    let catalog =
        TsConfigCatalog::from_visible_covering(&root, std::slice::from_ref(&root), &visible);

    assert_eq!(catalog.unrestricted_ownership.len(), 1);
    assert_eq!(
        catalog.configs[catalog.unrestricted_ownership[0]].path,
        root_config
    );
    assert_eq!(catalog.ownership_by_dir.len(), 1);
    assert!(catalog
        .ownership_by_dir
        .contains_key(&real_path(&nested_dir).unwrap()));
    assert!(catalog
        .fallback_by_dir
        .contains_key(&real_path(&root).unwrap()));
    assert!(catalog
        .fallback_by_dir
        .contains_key(&real_path(&nested_dir).unwrap()));
    assert_eq!(
        catalog.provenance_for(&importer).config,
        Some(nested_config)
    );
}

#[test]
fn catalog_builder_canonicalizes_the_inventory_only_for_an_existing_miss() {
    let root = trailing_directory_include_tsconfig_fixture();
    let config = root.join("tsconfig.json");
    let visible = [config.clone()];
    let builder = CatalogBuilder::new(&root, &[], &visible, None, None);

    assert!(builder.is_visible(&config));
    assert!(!builder.is_visible(&root.join("missing.json")));
    assert!(builder.visible_real.get().is_none());
    assert!(!builder.is_visible(&root.join("src/entry.ts")));
    assert!(builder.visible_real.get().is_some());
}

#[test]
fn catalog_builder_helpers_cover_fallback_resolution_shapes() {
    let root = workspace_tsconfig_fixture();
    let builder = CatalogBuilder::new(&root, &[], &[], None, None);
    assert!(builder.rooted_candidates().is_empty());
    assert_eq!(
        builder.resolve_config_value(&root, "./tsconfig").unwrap(),
        root.join("tsconfig.json")
    );
    assert_eq!(
        builder.resolve_config_value(&root, ".").unwrap(),
        root.join("tsconfig.json")
    );
    assert!(builder
        .resolve_package_extends(&root, "@missing/tsconfig")
        .is_err());

    let catalog = TsConfigCatalog::forced(&root, empty_config(&root), None);
    let resolver = ScopedImportResolver::unbounded(&catalog);
    assert!(resolver
        .resolve("./missing", &root.join("src/entry.ts"))
        .is_none());
}
