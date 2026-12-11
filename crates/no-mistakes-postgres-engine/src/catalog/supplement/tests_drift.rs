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

pub(super) fn load_public_fixture(sql: &str, catalog: &str) -> super::CatalogSupplement {
    let root = fixture_root();
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(sql)).unwrap());
    let state = SchemaState::from_named_files(&[(sql, &facts)]);
    supplement_from_file(&state, Some("public"), &root, catalog, &FsSources).unwrap()
}

fn projection_fixture() -> super::CatalogSupplement {
    load_public_fixture("projection-conflicts.sql", "projection-conflicts.json")
}

#[test]
fn relation_kind_conflicts_follow_the_selected_projection() {
    let result = projection_fixture();
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let db = result.project(CatalogTreatment::Database).unwrap();
    let skip = result.project(CatalogTreatment::Skip).unwrap();
    for (name, expected_kind) in [
        ("current_entries", "view"),
        ("cached_entries", "materialized view"),
    ] {
        let conflict = result
            .conflicts
            .iter()
            .find(|conflict| conflict.object == format!("table:public.{name}"))
            .unwrap();
        assert_eq!(conflict.field, "relationKind");
        assert_eq!(conflict.migration_value, "table");
        assert_eq!(conflict.catalog_value, expected_kind);
        assert!(sql.table(name).is_some());
        assert!(db.table(name).is_none());
        assert_eq!(
            db.view_relation(name).unwrap().materialized,
            expected_kind == "materialized view"
        );
        assert!(skip.table(name).is_none());
        assert!(skip.view_relation(name).is_none());
    }
}

#[test]
fn column_and_trigger_conflicts_keep_sql_values_and_catalog_evidence() {
    let result = projection_fixture();
    for (object, field, sql, db) in [
        (
            "table:public.entries",
            "comment",
            serde_json::json!("migration table"),
            serde_json::json!("database table"),
        ),
        (
            "column:public.entries.id",
            "identity",
            serde_json::json!("a"),
            serde_json::json!("d"),
        ),
        (
            "column:public.entries.amount",
            "nullable",
            serde_json::json!(false),
            serde_json::json!(true),
        ),
        (
            "column:public.entries.amount",
            "comment",
            serde_json::json!("migration column"),
            serde_json::json!("database column"),
        ),
        (
            "column:public.entries.amount",
            "defaultExpression",
            serde_json::json!("1"),
            serde_json::json!("2"),
        ),
        (
            "column:public.entries.doubled",
            "generated",
            serde_json::json!("stored"),
            serde_json::json!("virtual"),
        ),
        (
            "column:public.entries.doubled",
            "generatedExpression",
            serde_json::json!("amount * 2"),
            serde_json::json!("amount * 3"),
        ),
        (
            "column:public.entries.doubled",
            "ordinalPosition",
            serde_json::json!(3),
            serde_json::json!(2),
        ),
        (
            "column:public.entries.legacy",
            "presence",
            serde_json::json!(true),
            serde_json::json!(false),
        ),
        (
            "column:public.entries.added",
            "presence",
            serde_json::json!(false),
            serde_json::json!(true),
        ),
    ] {
        let conflict = result
            .conflicts
            .iter()
            .find(|conflict| conflict.object == object && conflict.field == field)
            .unwrap_or_else(|| panic!("missing {field} conflict on {object}"));
        assert_eq!(conflict.migration_value, sql, "{object}.{field}");
        assert_eq!(conflict.catalog_value, db, "{object}.{field}");
    }
    let trigger = result
        .conflicts
        .iter()
        .find(|conflict| conflict.object == "trigger:public.entries.entries_audit")
        .unwrap();
    assert_eq!(trigger.field, "definition");
    assert_eq!(trigger.category, Some(SchemaCoverageCategory::Triggers));
    assert!(trigger.migration_value.is_null());
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let db = result.project(CatalogTreatment::Database).unwrap();
    let sql_entries = sql.table("entries").unwrap();
    let db_entries = db.table("entries").unwrap();
    assert!(sql_entries.triggers.is_empty());
    assert_eq!(db_entries.triggers[0].name, "entries_audit");
    assert_eq!(sql_entries.comment.as_deref(), Some("migration table"));
    assert_eq!(db_entries.comment.as_deref(), Some("database table"));
}
