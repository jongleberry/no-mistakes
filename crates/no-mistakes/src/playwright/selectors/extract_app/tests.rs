use crate::playwright::selectors::collect_app_selectors_with_sources;
#[test]
fn collect_app_selectors_with_sources_reuses_the_prepared_store() {
    use crate::codebase::ts_source::{FileInventory, SourceStore};
    use std::sync::Arc;

    let root = crate::playwright::test_support::fixture_path(&[
        "ast-snippets",
        "selectors",
        "collect-app",
    ]);
    let page = root.join("page.tsx");
    let inventory = Arc::new(FileInventory::from_paths(std::slice::from_ref(&page)));
    let store = SourceStore::new(inventory);
    let attributes = vec!["data-testid".to_string()];

    let first = collect_app_selectors_with_sources(&root, &attributes, Some(&store)).unwrap();
    let reads = store.physical_read_count();
    assert_eq!(first.len(), 1);
    assert!(reads >= 1);

    let second = collect_app_selectors_with_sources(&root, &attributes, Some(&store)).unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(store.physical_read_count(), reads);
}

#[test]
fn collect_app_selectors_source_does_not_read_the_filesystem_directly() {
    let source = include_str!("../../../../../no-mistakes-playwright/src/selectors/extract_app.rs");
    assert!(!source.contains("std::fs::read_to_string"));
    assert!(source.contains("read_prepared_or_open"));
}
