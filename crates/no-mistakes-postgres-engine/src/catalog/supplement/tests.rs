use super::{supplement_from_file, supplement_from_value, CatalogTreatment};
use crate::test_support::FsSources;
use crate::{SchemaProvenance, SchemaState};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory};
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/schema-supplement")
}

fn fixture() -> (PathBuf, SchemaState) {
    let root = fixture_root();
    let name = "01_accounts.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    (root, SchemaState::from_named_files(&[(name, &facts)]))
}

#[test]
fn fills_unknown_categories_and_keeps_index_operational_flags() {
    let (root, state) = fixture();
    let result = supplement_from_file(&state, None, &root, "catalog.json", &FsSources).unwrap();
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert_eq!(catalog.declared_schema(), Some("public"));
    let archive = catalog.table("account_archive").unwrap();
    assert_eq!(
        archive
            .columns
            .iter()
            .map(|column| column.name.as_str())
            .collect::<Vec<_>>(),
        ["id", "email"]
    );
    assert_eq!(
        archive.primary_key.as_deref(),
        Some(["id".to_string()].as_slice())
    );
    let index = &catalog.table("accounts").unwrap().indexes[0];
    assert!(!index.ready && !index.valid);
    assert!(
        catalog
            .relation_row_security("account_archive")
            .unwrap()
            .enabled
    );
    assert!(result.has_database_index_state("public.accounts"));
    assert_eq!(archive.triggers[0].name, "archive_audit");
}

#[test]
fn supplied_catalog_conflicts_preserve_proven_values_and_support_other_treatments() {
    let (root, state) = fixture();
    let snapshot =
        serde_json::from_str(&std::fs::read_to_string(root.join("catalog.json")).unwrap()).unwrap();
    let result = supplement_from_value(&state, Some("public"), snapshot).unwrap();
    assert_eq!(result.conflicts.len(), 1);
    let conflict = &result.conflicts[0];
    assert_eq!(conflict.object, "column:public.accounts.id");
    assert_eq!(conflict.category, Some(SchemaCoverageCategory::Columns));
    assert_eq!(
        conflict.migration,
        SchemaProvenance::new("01_accounts.sql", 2)
    );
    assert_eq!(conflict.migration_value, serde_json::json!("bigint"));
    assert_eq!(conflict.catalog_value, serde_json::json!("integer"));
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let db = result.project(CatalogTreatment::Database).unwrap();
    let skip = result.project(CatalogTreatment::Skip).unwrap();
    assert_eq!(
        sql.table("accounts").unwrap().columns[0].data_type,
        "bigint"
    );
    assert_eq!(
        db.table("accounts").unwrap().columns[0].data_type,
        "integer"
    );
    assert!(skip.table("accounts").is_none());
    assert!(skip.table("account_archive").is_some());
}

#[test]
fn rejects_stale_or_incompatible_catalogs() {
    let (root, state) = fixture();
    assert!(supplement_from_file(&state, None, &root, "old-catalog.json", &FsSources).is_err());
    assert!(
        supplement_from_file(&state, Some("audit"), &root, "catalog.json", &FsSources).is_err()
    );
}

#[test]
fn missing_opaque_target_stays_unavailable() {
    let (root, state) = fixture();
    let result =
        supplement_from_file(&state, None, &root, "missing-archive.json", &FsSources).unwrap();
    assert!(!result.has_complete_category(SchemaCoverageCategory::Columns));
    assert!(state
        .opaque_statements
        .iter()
        .any(|statement| !result.resolves_statement(statement)));
    assert!(result
        .project(CatalogTreatment::Sql)
        .unwrap()
        .table("account_archive")
        .unwrap()
        .columns
        .is_empty());
}

#[test]
fn catalog_cannot_resolve_unidentified_ddl_targets() {
    use SchemaCoverageCategory as Category;
    let root = fixture_root();
    let files = ["01_accounts.sql", "02_unresolved.sql"].map(|name| {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
        (name, facts)
    });
    let state =
        SchemaState::from_named_files(&files.each_ref().map(|(name, facts)| (*name, facts)));
    let result = supplement_from_file(&state, None, &root, "catalog.json", &FsSources).unwrap();
    let unresolved = state
        .opaque_statements
        .iter()
        .filter(|statement| statement.file == "02_unresolved.sql")
        .collect::<Vec<_>>();
    assert_eq!(
        unresolved
            .iter()
            .map(|statement| statement.line)
            .collect::<Vec<_>>(),
        [1, 3, 4, 5]
    );
    assert_eq!(unresolved[0].categories, [Category::Indexes]);
    assert!(state
        .relations
        .contains_key(&("public".into(), "qualified".into())));
    assert!(!result.has_complete_category(Category::Indexes));
    assert!(unresolved
        .iter()
        .all(|statement| !result.resolves_statement(statement)));
}

#[test]
fn reports_structural_disagreements_and_preserves_proven_objects() {
    use crate::catalog::from_state::snapshot_from_state;

    let root = fixture_root();
    let load = |name: &str| {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
        SchemaState::from_named_files(&[(name, &facts)])
    };
    let migration = load("structures-migration.sql");
    let database = load("structures-database.sql");
    let snapshot = snapshot_from_state(&database, Some("public"));
    let result = super::merge::merge(
        &migration,
        Some("public"),
        "structures-database.sql".to_string(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    let structures = result
        .conflicts
        .iter()
        .map(|conflict| conflict.object.as_str())
        .collect::<Vec<_>>();
    for object in [
        "constraint:public.entries.entries_parent_fk",
        "constraint:public.entries.entries_other_fk",
        "constraint:public.entries.entries_email_key",
        "constraint:public.entries.entries_parent_key",
        "constraint:public.entries.entries_check",
        "index:public.entries.entries_parent_idx",
        "index:public.entries.entries_field_idx",
        "index:public.entries.entries_id_idx",
        "table:public.events",
    ] {
        assert!(structures.contains(&object), "{structures:?}");
    }
    for object in [
        "index:public.entries.entries_email_expr_idx",
        "constraint:public.entries.entries_same_fk",
        "constraint:public.entries.entries_same_key",
    ] {
        assert!(!structures.contains(&object), "{structures:?}");
    }
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let db = result.project(CatalogTreatment::Database).unwrap();
    assert!(sql
        .table("entries")
        .unwrap()
        .indexes
        .iter()
        .any(|index| index.name == "entries_parent_idx"));
    assert!(db
        .table("entries")
        .unwrap()
        .indexes
        .iter()
        .any(|index| index.name == "entries_id_idx"));
}
