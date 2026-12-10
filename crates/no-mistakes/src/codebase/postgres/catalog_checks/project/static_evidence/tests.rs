use super::{for_queries, scoped_projection, SchemaState};
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::Path;

#[test]
fn scoped_projection_retains_proven_tables_after_a_cross_schema_parent_change() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let fixture = RepoPath::parse(
        "test-cases/codebase-analysis/postgres-idempotent-guards/fixture/review-cross-schema.sql",
    )
    .unwrap();
    let sql = std::fs::read_to_string(fixture.to_os_path(root)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    let evidence = for_queries(&state, Some("public"));
    assert!(!evidence.query_schema_complete);
    let (catalog, evidence) = scoped_projection(&state, Some("public"), evidence)
        .unwrap()
        .unwrap();
    assert!(evidence.query_schema_complete);
    assert!(catalog.resolves_to_skipped_table("public.child"));
    assert!(catalog.resolves_to_skipped_table("public.required"));
    assert_eq!(
        catalog.unique_keys("public.readers"),
        [vec![String::from("id")]]
    );
}
