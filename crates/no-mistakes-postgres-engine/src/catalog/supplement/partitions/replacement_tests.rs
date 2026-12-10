use super::super::{
    static_projection, supplement_from_file, tests::fixture_root, CatalogTreatment,
};
use crate::test_support::FsSources;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

#[test]
fn conditional_foreign_replacement_and_policy_cascade_reconcile_with_live_catalog() {
    let root = fixture_root().join("foreign-partition");
    let names = ["conditional-replacement.sql", "policy-cascade.sql"];
    let facts = names
        .map(|name| extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap()));
    let state = SchemaState::from_named_files(&[(names[0], &facts[0]), (names[1], &facts[1])]);
    let replay = static_projection(&state, Some("public")).unwrap();
    for (table, expected) in [("events", None), ("isolated", Some(true))] {
        let partition = replay.table(table).unwrap().partition_key.as_ref().unwrap();
        assert_eq!(partition.default_leaf_only, expected, "{table}");
    }
    assert!(!state
        .relation("public", "accounts")
        .unwrap()
        .coverage
        .rls
        .is_proven());
    assert!(state
        .relation("public", "local_accounts")
        .unwrap()
        .coverage
        .rls
        .is_proven());

    let result = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "replacement-catalog.json",
        &FsSources,
    )
    .unwrap();
    assert!(
        result
            .conflicts
            .iter()
            .all(|entry| entry.field != "rowSecurity"),
        "{:?}",
        result.conflicts
    );
    let catalog = result.project(CatalogTreatment::Database).unwrap();
    assert!(catalog
        .relation_row_security("accounts")
        .unwrap()
        .policies
        .is_empty());
    assert!(catalog
        .relation_row_security("local_accounts")
        .unwrap()
        .policies
        .contains_key("visible_local"));
}
