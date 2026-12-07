use super::{supplement_from_file, supplement_from_value, CatalogTreatment};
use crate::test_support::FsSources;
use crate::{SchemaProvenance, SchemaState};
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaCoverageCategory};
use std::path::PathBuf;

pub(super) fn fixture_root() -> PathBuf {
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
    assert!(result.has_complete_database_index_state());
    assert!(result.has_complete_database_projection_index_state());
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
    let accounts = skip.table("accounts").unwrap();
    assert_eq!(accounts.columns.len(), 1);
    assert_eq!(accounts.columns[0].name, "email");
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

fn projection_fixture() -> super::CatalogSupplement {
    let root = fixture_root();
    let name = "projection-conflicts.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    supplement_from_file(&state, None, &root, "projection-conflicts.json", &FsSources).unwrap()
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

#[test]
fn catalog_supplies_partition_facts_and_ctas_index_state() {
    let result = projection_fixture();
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let events = sql.table("events").unwrap();
    assert_eq!(sql.has_descendants("events"), Some(true));
    assert_eq!(sql.has_descendants("detached_events"), Some(false));
    assert_eq!(events.omitted_partition_leaves, Some(1));
    assert_eq!(
        events.partition_key.as_ref().unwrap().default_only,
        Some(false)
    );
    assert!(sql.table("detached_events").unwrap().partition_of.is_none());
    assert_eq!(
        sql.table("future_events").unwrap().partition_of.as_deref(),
        Some("events")
    );
    assert!(!result.conflicts.iter().any(|conflict| {
        conflict.relation == "public.future_events" || conflict.relation == "public.copied_entries"
    }));
    let copied = sql.table("copied_entries").unwrap();
    assert_eq!(copied.columns[0].name, "id");
    assert!(copied.indexes[0].valid);
    assert!(result.has_database_index_state("copied_entries"));
    assert!(!result.has_complete_database_index_state());
    assert!(sql.table("database_only").is_some());
    assert!(sql.relation_row_security("database_only").is_none());
    assert!(!result.has_database_index_state("audit.entries"));
}

#[test]
fn static_index_information_has_no_observed_operational_state() {
    let (_, state) = fixture();
    let catalog = super::static_projection(&state, Some("public")).unwrap();
    let index = &catalog.table("accounts").unwrap().indexes[0];
    assert_eq!(index.name, "accounts_email_idx");
    assert!(!index.valid);
    assert!(!index.ready);
    assert!(!index.live);
}

#[test]
fn invalid_supplied_table_fails_before_conflict_treatment() {
    let (root, state) = fixture();
    let result = supplement_from_file(&state, None, &root, "projection-invalid.json", &FsSources);
    let error = result
        .err()
        .expect("invalid table kind should fail validation");
    assert!(error
        .to_string()
        .contains("table accounts has unsupported relation kind sequence"));
    let old =
        serde_json::from_str(&std::fs::read_to_string(root.join("old-catalog.json")).unwrap())
            .unwrap();
    assert!(supplement_from_value(&state, None, old).is_err());
}

fn semantic_comparison_fixture() -> super::CatalogSupplement {
    let root = fixture_root();
    let name = "semantic-comparison.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    supplement_from_file(&state, None, &root, "semantic-comparison.json", &FsSources).unwrap()
}

#[test]
fn agrees_with_database_deparsing_but_reports_changed_defaults_and_actions() {
    let result = semantic_comparison_fixture();
    let conflicts = result
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(
        conflicts,
        [
            ("column:public.entries.cast_text", "defaultExpression"),
            ("column:public.entries.changed_tags", "defaultExpression"),
            ("constraint:public.entries.entries_drift_fk", "definition"),
        ]
        .into()
    );
}

#[test]
fn omitted_partition_leaves_preserve_unrelated_coverage_without_index_state() {
    let result = semantic_comparison_fixture();
    for category in SchemaCoverageCategory::ALL {
        assert!(result.has_complete_category(category), "{category:?}");
    }
    assert!(result.has_database_index_state("entries"));
    assert!(!result.has_database_index_state("events_default"));
    assert!(!result.has_complete_database_projection_index_state());
}

#[test]
fn index_null_distinctness_must_match_before_reusing_runtime_state() {
    let root = fixture_root();
    let load = |name: &str| {
        let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
        SchemaState::from_named_files(&[(name, &facts)])
    };
    let migration = load("index-null-distinctness-migration.sql");
    let snapshot = crate::catalog::from_state::snapshot_from_state(
        &load("index-null-distinctness-database.sql"),
        Some("public"),
    );
    let result = super::merge::merge(
        &migration,
        Some("public"),
        "index-null-distinctness-database.sql".to_string(),
        snapshot,
        Default::default(),
    )
    .unwrap();
    assert_eq!(result.conflicts.len(), 1);
    assert!(!result.has_complete_database_index_state());
    assert!(result.has_complete_database_projection_index_state());
    assert_eq!(
        result.conflicts[0].object,
        "index:public.entries.entries_nullable_key_idx"
    );
    let sql = result.project(CatalogTreatment::Sql).unwrap();
    let db = result.project(CatalogTreatment::Database).unwrap();
    let index_states = |catalog: &crate::SchemaCatalog| {
        catalog
            .table("entries")
            .unwrap()
            .indexes
            .iter()
            .map(|idx| (idx.name.clone(), idx.valid && idx.ready && idx.live))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let mut expected = index_states(&db);
    assert_eq!(expected.len(), 3);
    assert!(expected.values().all(|valid| *valid));
    expected.insert("entries_nullable_key_idx".to_owned(), false);
    assert_eq!(index_states(&sql), expected);
    for catalog in [&sql, &db] {
        let bounded = catalog.bounded_unique_indexes("entries");
        assert_eq!(bounded.len(), 1);
        assert_eq!(bounded[0].name, "entries_stable_key_idx");
        assert!(bounded[0].nulls_not_distinct);
    }
}

#[test]
fn public_observation_preserves_other_schemas_and_defaults_relation_kind() {
    let root = fixture_root();
    let name = "review-scope.sql";
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(name)).unwrap());
    let state = SchemaState::from_named_files(&[(name, &facts)]);
    let result = super::supplement_from_value(
        &state,
        None,
        serde_json::from_reader(std::fs::File::open(root.join("review-scope.json")).unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(result.conflicts.is_empty(), "{:?}", result.conflicts);
    let catalog = result.project(CatalogTreatment::Sql).unwrap();
    assert!(catalog.relation("public.entries").is_some());
    assert!(catalog.table("audit.entries").is_some());
    assert!(!result.has_database_index_state("audit.entries"));
}
