use super::*;

#[test]
fn conditional_sql_helper_matches_full_collection() {
    let saved = crate::test_support::materialize_saved_fixture(
        &fixture().join("../../sql-conditions/fixture"),
    );
    let root = crate::codebase::ts_resolver::normalize_path(saved.path());
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let narrow = prepared(&root, &files, &config);
    assert!(eligible(&narrow, None));
    let mut full = narrow.clone();
    full.embedded_sql = false;
    let run = |plan| {
        let facts = collect_single(&root, files.clone(), plan);
        findings(&root, &files, &sources, &config, &facts)
    };
    let expected = run(full);
    assert_eq!(expected.len(), 1);
    assert_eq!(run(narrow), expected);
}
