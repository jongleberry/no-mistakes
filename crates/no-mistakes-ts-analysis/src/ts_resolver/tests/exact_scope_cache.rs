use super::*;

#[test]
fn exact_scope_cache_binds_to_the_first_catalog_and_refuses_another() {
    let root = workspace_tsconfig_fixture();
    let first = TsConfigCatalog::forced(&root, empty_config(&root), None);
    let second = TsConfigCatalog::forced(&root, empty_config(&root), None);

    let exact = ImportResolutionCache::sharing_exact_scopes();
    assert!(ScopedImportResolver::unbounded(&first)
        .with_shared_cache(&exact)
        .shared_cache
        .is_some());
    assert!(ScopedImportResolver::unbounded(&first)
        .with_shared_cache(&exact)
        .shared_cache
        .is_some());
    assert!(ScopedImportResolver::unbounded(&second)
        .with_shared_cache(&exact)
        .shared_cache
        .is_none());

    let ordinary = ImportResolutionCache::default();
    for catalog in [&first, &second] {
        assert!(ScopedImportResolver::unbounded(catalog)
            .with_shared_cache(&ordinary)
            .shared_cache
            .is_some());
    }
}
