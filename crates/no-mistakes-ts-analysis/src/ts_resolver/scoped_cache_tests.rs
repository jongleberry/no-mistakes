use super::*;

thread_local! {
    pub(super) static STANDALONE_BUILDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[test]
fn scoped_lookups_skip_standalone_cache_construction() {
    let root = catalog_held_tests::fixture("shadowed-alias");
    let catalog = catalog_held_tests::covering(&root, &["feature"]);
    let scoped = ScopedImportResolver::unbounded(&catalog);
    let before = STANDALONE_BUILDS.with(std::cell::Cell::get);
    let first = scoped.resolver_for(&root.join("feature/importer.ts"));
    let second = scoped.resolver_for(&root.join("feature/local.ts"));

    assert!(Arc::ptr_eq(&first.cache, &second.cache));
    assert_eq!(STANDALONE_BUILDS.with(std::cell::Cell::get), before);
}
