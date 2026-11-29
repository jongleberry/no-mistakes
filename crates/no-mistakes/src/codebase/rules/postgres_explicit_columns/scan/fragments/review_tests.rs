#[test]
fn incomplete_fragments_resolve_distinct_dotted_aliases_and_enclosing_scopes() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-explicit-columns/fixture/fragment-review/fragments");
    for (name, expected) in [
        ("dotted-qualified", None),
        ("dotted-alias", Some("narrow_tags")),
        ("outer-mutation", Some("entries")),
        ("hidden-join", Some("entries")),
        ("hidden-complete-join", None),
    ] {
        let sql = std::fs::read_to_string(root.join(format!("{name}.sql"))).unwrap();
        let stars = super::super::fragment_parse::extract_fragment_stars(&sql, None);
        assert_eq!(stars.len(), 1, "{name}: {stars:?}");
        assert_eq!(stars[0].relation.as_deref(), expected, "{name}");
    }
    let sql = std::fs::read_to_string(root.join("shadowed-table-function.sql")).unwrap();
    let stars = super::super::fragment_parse::extract_fragment_stars(&sql, None);
    assert!(stars.is_empty(), "{stars:?}");
}
