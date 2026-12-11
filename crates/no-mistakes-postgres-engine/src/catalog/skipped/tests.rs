use super::SkippedCatalogObjects;
use crate::catalog::supplement::static_query_projection;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn final_review_omission_names_index_preserves_ambiguity_and_work_bound() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/postgres-idempotent-guards/fixture/final-review-omission-names.sql"
    ));
    let facts = extract_migration_facts(sql);
    let state = SchemaState::from_migration_files(&[&facts]);
    let omitted = [
        ("public", "shared_table"),
        ("public", "shared_view"),
        ("public", "ambiguous_kind"),
        ("staging", "ambiguous_kind"),
        ("public", "only_table"),
        ("public", "only_view"),
    ]
    .map(|(schema, name)| (schema.into(), name.into()))
    .into();
    let catalog = static_query_projection(&state, None, omitted).unwrap();
    assert!(catalog.resolves_to_skipped_table("only_table"));
    assert!(catalog.resolves_to_skipped_view("only_view"));
    assert!(!catalog.resolves_to_skipped_view("only_table"));
    assert!(!catalog.resolves_to_skipped_table("shared_table"));
    assert!(!catalog.resolves_to_skipped_view("shared_view"));
    assert!(!catalog.resolves_to_skipped_table("ambiguous_kind"));
    assert!(catalog.resolves_to_skipped_table("public.ambiguous_kind"));

    let mut prepared: SkippedCatalogObjects = catalog.skipped.clone();
    let retained = catalog.model_tables.keys().chain(catalog.views.keys());
    let expected_visits = retained.clone().count();
    let mut visits = 0;
    prepared.index_omissions(retained.inspect(|_| visits += 1));
    assert_eq!(visits, expected_visits);
    assert_eq!(prepared.unique_omissions, catalog.skipped.unique_omissions);
}
