use crate::schema_state::{SchemaRelation, SchemaState};

fn schema_relations<'a>(
    state: &'a SchemaState,
    schema: &'a str,
) -> impl Iterator<Item = &'a SchemaRelation> {
    state
        .relations
        .range((schema.to_owned(), String::new())..)
        .take_while(move |((owner, _), _)| owner == schema)
        .map(|(_, relation)| relation)
}

#[test]
fn temp_catalog_candidate_inventory_is_limited_to_the_temp_schema() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture/review-catalog-schema-range.sql"
    ));
    let (before_drop, _) = sql.split_once("DROP TABLE pg_temp.staging;").unwrap();
    let facts = crate::extract_migration_facts(before_drop);
    let mut state = super::super::super::steps::init_state(&[("fixture.sql", &facts)]);
    super::super::super::replay_file(
        &mut state,
        &mut Default::default(),
        "fixture.sql",
        &facts,
        0,
        false,
    );
    assert_eq!(state.relations.len(), 4);
    assert!(super::schema_name_taken(&state, "pg_temp", "staging"));
    let candidates: Vec<_> = schema_relations(&state, "pg_temp")
        .map(|relation| relation.name.as_str())
        .collect();
    assert_eq!(candidates, ["staging"]);
    assert!(!super::super::super::guards::bare_catalog_is_visible(
        &state,
        "pg_constraint"
    ));

    let facts = crate::extract_migration_facts(sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    assert!(state
        .relation("public", "items")
        .unwrap()
        .check_constraints
        .is_empty());
    assert!(state
        .relation("public", "entries")
        .unwrap()
        .check_constraints
        .contains_key("entries_check"));
}
