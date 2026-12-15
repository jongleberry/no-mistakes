use super::findings;
use std::path::PathBuf;
#[test]
fn exact_missing_prepared_conflict_locations_return_an_error() {
    let sql = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres-facts/source/conflict-location-demand.sql"),
    )
    .unwrap();
    let facts = no_mistakes_postgres_engine::extract_sql_statement_facts(&sql);
    assert!(facts.variant_locations.is_none());
    let error = findings(
        "query.ts",
        7,
        &sql,
        &facts,
        &no_mistakes_postgres_engine::SchemaCatalog::default(),
        true,
    )
    .expect_err("missing exact locations must fail closed");
    let message = format!("{error:#}");
    assert!(
        message.contains("prepared SQL conflict locations are missing"),
        "{message}"
    );
    assert!(message.contains("query.ts:7"), "{message}");
}
