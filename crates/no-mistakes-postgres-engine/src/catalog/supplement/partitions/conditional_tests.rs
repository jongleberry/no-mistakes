use super::super::{
    migration_shape_projection, static_projection, supplement_from_file, tests::fixture_root,
    CatalogTreatment,
};
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

#[test]
fn conditional_partition_attachment_withholds_exemption_for_both_candidate_parents() {
    let root = fixture_root().join("foreign-partition");
    let name = "conditional-partition-parents.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let catalog = static_projection(&state, Some("public")).unwrap();
    for (table, expected) in [("east", None), ("west", None), ("isolated", Some(true))] {
        let key = catalog
            .table(table)
            .unwrap()
            .partition_key
            .as_ref()
            .unwrap_or_else(|| panic!("missing key for {table}: {:?}", state.opaque_statements));
        assert_eq!(key.default_leaf_only, expected, "{table}");
    }
}

#[test]
fn conditional_partition_creation_respects_complete_catalog_omission_counts() {
    let root = fixture_root().join("foreign-partition");
    let name = "conditional-partition-create.sql";
    let sql = std::fs::read_to_string(root.join(name)).unwrap();
    let facts = extract_migration_facts(&sql);
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    for (catalog, may_be_present) in [
        ("conditional-partition-absent.json", false),
        ("conditional-partition-omitted.json", true),
    ] {
        let supplement =
            supplement_from_file(&state, Some("public"), &root, catalog, &FsSources).unwrap();
        assert!(
            supplement.conflicts.is_empty(),
            "{:?}",
            supplement.conflicts
        );
        let projected = supplement.project(CatalogTreatment::Sql).unwrap();
        assert_eq!(projected.table("events_archive").is_some(), may_be_present);
        let shape = migration_shape_projection(&state, Some("public"), Some(&supplement)).unwrap();
        assert_eq!(shape.table("events_archive").is_some(), may_be_present);
    }
}
