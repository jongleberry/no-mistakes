use super::*;
use crate::bounded_statements::test_support::fixture_root;
use no_mistakes_postgres_engine::extract_sql_statement_facts;

#[test]
fn builtin_pins_require_columns_present_in_every_supported_version() {
    let root = fixture_root().join("catalog-resolution");
    let catalog =
        SchemaCatalog::from_json(&std::fs::read_to_string(root.join("catalog.json")).unwrap())
            .unwrap();
    let sql = std::fs::read_to_string(root.join("sql/system-column-owners.sql")).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    let [stable, optional, inherited] = facts.bounds.as_slice() else {
        panic!("expected three statements");
    };
    assert_eq!(
        owners(&stable.query.items, &catalog).get("inhrelid"),
        Some(&0)
    );
    assert!(owners(&optional.query.items, &catalog).is_empty());
    assert!(owners(&inherited.query.items, &catalog).is_empty());
}
