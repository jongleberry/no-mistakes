use super::Occurrences;
use crate::{extract_sql_statement_facts, SchemaCatalog};

#[test]
fn duplicate_or_missing_relation_evidence_does_not_create_a_match() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/catalog-logical-scope/occurrences.sql"
    ));
    let catalog = SchemaCatalog::from_json(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/catalog-logical-scope/baseline/schema.json"
    )))
    .unwrap();
    let mut facts = extract_sql_statement_facts(sql);
    let relations = facts
        .selects
        .iter_mut()
        .take(4)
        .flat_map(|select| &mut select.relations)
        .collect::<Vec<_>>();
    assert_eq!(relations.len(), 4);
    let index = Occurrences::new(&relations, &catalog);
    let matches = facts
        .bounds
        .iter()
        .flat_map(|fact| &fact.query.items)
        .map(|item| index.matching(item, &catalog))
        .collect::<Vec<_>>();
    assert!(catalog.bounded_relation("parent_accounts").is_some());
    assert_eq!(matches, [None, None, Some(2), Some(3), None, None]);
}
