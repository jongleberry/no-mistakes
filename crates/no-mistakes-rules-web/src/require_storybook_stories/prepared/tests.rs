#[test]
fn aggregate_storybook_reuses_the_scoped_tsconfig_catalog() {
    let prepared = include_str!("../prepared.rs");

    assert!(prepared.contains("ScopedImportResolver::new_in_session"));
    assert!(prepared.contains("prepared_tsconfig_catalog"));
    assert!(prepared.contains(".files()"));
    assert_eq!(
        prepared
            .matches("ScopedImportResolver::new_in_session")
            .count(),
        1
    );
}
