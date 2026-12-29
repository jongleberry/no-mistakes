use super::{tags, template_relations};
use no_mistakes_postgres_sql::SqlAccess;

fn assert_reads(file: &str) {
    let path = crate::test_support::fixture_root("sql-append-candidates").join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    let facts = template_relations(&path, &source, &tags());
    assert_eq!(
        facts.dynamic_relations,
        [
            (2, "config.table".to_owned(), SqlAccess::Read),
            (6, "config.items".to_owned(), SqlAccess::Read),
        ]
        .into_iter()
        .collect()
    );
}

#[test]
fn bound_templates_and_initializers() {
    assert_reads("bound.ts");
}

#[test]
fn spacing_keeps_names_open() {
    assert_reads("spacing.ts");
}
