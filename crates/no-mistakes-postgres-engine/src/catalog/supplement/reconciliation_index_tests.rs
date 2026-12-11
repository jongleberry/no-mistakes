use super::{supplement_from_file, tests::fixture_root, CatalogTreatment};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn matching_expression_index_retains_observed_state_and_ordering_support() {
    let root = fixture_root();
    let name = "expression-index.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "expression-index.json", &FsSources).unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    assert!(result.has_database_index_state("contacts"));
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    let index = catalog
        .table("contacts")
        .unwrap()
        .indexes
        .iter()
        .find(|index| index.name == "idx_contacts__account_email_lower")
        .unwrap();
    assert!(index.valid && index.ready && index.live);
    assert_eq!(index.keys[1].column, None);
    assert_eq!(index.keys[1].expression, "lower(email)");
    assert!(index.keys[1].ordering_supported);
}

#[test]
fn reconciles_generated_text_membership_check() {
    let root = fixture_root().join("../catalog-generation/all-rules");
    let name = "schema.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result = supplement_from_file(
        &state,
        Some("catalog_demo"),
        &root,
        "schema.json",
        &FsSources,
    )
    .unwrap();
    assert!(
        !result.conflicts.iter().any(|conflict| {
            conflict.object == "constraint:catalog_demo.invoices.invoices_status_check"
        }),
        "{:?}",
        result.conflicts
    );
    assert!(
        !result
            .conflicts
            .iter()
            .any(|conflict| conflict.object == "view:catalog_demo.open_orders"),
        "{:?}",
        result.conflicts
    );
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog.view_relation("open_orders").is_some());
    assert_eq!(
        catalog.table("invoices").unwrap().check_constraints[0].name,
        "invoices_status_check"
    );
}

#[test]
fn membership_checks_with_different_literals_casts_or_types_still_conflict() {
    let root = fixture_root();
    let name = "membership-drift.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result =
        supplement_from_file(&state, None, &root, "membership-drift.json", &FsSources).unwrap();
    let conflicts: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| conflict.object.as_str())
        .collect();
    assert_eq!(
        conflicts,
        [
            "constraint:public.entries.changed_cast",
            "constraint:public.entries.changed_literals",
            "constraint:public.entries.non_text_membership",
        ]
    );
}

#[test]
fn hash_index_legacy_ordering_flag_does_not_conflict() {
    let root = fixture_root();
    let name = "hash-index-ordering.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);

    for catalog in [
        "hash-index-ordering-legacy.json",
        "hash-index-ordering-fresh.json",
    ] {
        let result = supplement_from_file(&state, None, &root, catalog, &FsSources).unwrap();
        assert!(
            result.conflicts.is_empty(),
            "{catalog}: {:?}",
            result.conflicts
        );
        let projected = result.project(CatalogTreatment::Sql).unwrap();
        let index = projected
            .table("hash_probe")
            .unwrap()
            .indexes
            .iter()
            .find(|index| index.name == "hash_probe_id_idx")
            .unwrap();
        assert!(!index.keys[0].ordering_supported, "{catalog}");
    }
}
