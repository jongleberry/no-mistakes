use super::Occurrences;
use crate::{extract_sql_statement_facts, SchemaCatalog};

#[test]
fn repeated_alias_on_one_line_has_no_unique_relation_occurrence() {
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
    assert_eq!(matches, [None, None, Some(2), Some(3)]);
}
