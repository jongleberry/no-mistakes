use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::PathBuf;

fn fixture() -> PathBuf {
    crate::test_support::rule_fixture_root("postgres-ddl-unanalyzable")
}

#[test]
fn migration_facts_keep_each_failed_chunk_but_not_real_discard() {
    let sql = std::fs::read_to_string(fixture().join("migrations/001.sql")).unwrap();
    let markers = extract_migration_facts(&sql).unanalyzable_statements;
    assert_eq!(markers.len(), 2, "{markers:?}");
    assert_eq!(markers[0].line, 3);
    assert!(markers[0].head.starts_with("ALTER TABLE accounts"));
    assert_eq!(markers[1].line, 6);
    assert!(markers[1].head.starts_with("FROBULATE accounts"));
}

#[test]
fn nested_do_markers_keep_individual_heads_and_lines() {
    let root = fixture().join("nested");
    let sql = std::fs::read_to_string(root.join("migrations/001.sql")).unwrap();
    let markers = extract_migration_facts(&sql).unanalyzable_statements;
    assert_eq!(markers.len(), 2, "{markers:?}");
    assert_eq!(
        markers.iter().map(|item| item.line).collect::<Vec<_>>(),
        [4, 5]
    );
    assert!(markers[0].head.contains("alpha"));
    assert!(markers[1].head.contains("beta"));
}

#[test]
fn copied_columns_are_optional() {
    let path = crate::test_support::rule_fixture_root("postgres-generated-column-predicates")
        .join("copied-generated/sql/schema.sql");
    let facts = extract_migration_facts(&std::fs::read_to_string(path).unwrap());
    assert_eq!(super::statements(&facts, false).count(), 0);
    assert_eq!(
        super::statements(&facts, true).collect::<Vec<_>>(),
        [(5, "CREATE TABLE LIKE", true)]
    );
}
