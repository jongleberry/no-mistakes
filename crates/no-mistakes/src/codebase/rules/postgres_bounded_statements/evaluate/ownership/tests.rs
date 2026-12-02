use super::*;
use crate::codebase::postgres::extract_sql_statement_facts;

#[test]
fn builtin_pins_require_columns_present_in_every_supported_version() {
    let root = crate::test_support::rule_fixture_root("postgres-bounded-statements")
        .join("catalog-resolution");
    let catalog = SchemaCatalog::from_json(
        &std::fs::read_to_string(root.join("catalog.json")).unwrap(),
    )
    .unwrap();
    let sql = std::fs::read_to_string(root.join("sql/system-column-owners.sql")).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed);
    let [stable, optional, inherited] = facts.bounds.as_slice() else {
        panic!("expected three statements");
    };
    assert_eq!(owners(&stable.query.items, &catalog).get("inhrelid"), Some(&0));
    assert!(owners(&optional.query.items, &catalog).is_empty());
    assert!(owners(&inherited.query.items, &catalog).is_empty());
}
