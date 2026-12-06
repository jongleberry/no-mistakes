use super::*;
use crate::codebase::postgres::{SqlColumnMetadata, SqlCreateTableMetadata, SqlSchemaFileFacts};
use std::path::PathBuf;

fn generated_col(name: &str) -> SqlColumnMetadata {
    SqlColumnMetadata {
        name: name.to_string(),
        type_name: None,
        constraints: Vec::new(),
        is_primary_key: false,
        is_generated: true,
        generated_expression: None,
        generated_function: None,
        generated_function_arg_columns: Vec::new(),
        generated_source_columns: Vec::new(),
    }
}

fn plain_col(name: &str) -> SqlColumnMetadata {
    SqlColumnMetadata {
        name: name.to_string(),
        type_name: None,
        constraints: Vec::new(),
        is_primary_key: false,
        is_generated: false,
        generated_expression: None,
        generated_function: None,
        generated_function_arg_columns: Vec::new(),
        generated_source_columns: Vec::new(),
    }
}

#[test]
fn collects_generated_columns_and_extra_tables() {
    let schema = [SqlSchemaFileFacts {
        path: PathBuf::from("schema.sql"),
        tables: vec![SqlCreateTableMetadata {
            table_name: "items".to_string(),
            columns: vec![plain_col("id"), generated_col("created_at")],
        }],
        ..Default::default()
    }];
    let extra = [ExtraGeneratedColumn {
        table: "votes".to_string(),
        column: "created_at".to_string(),
    }];
    let catalog = catalog_from_tables(&live_tables(&[&schema[0]], &LiveTables::default()), &extra);
    assert!(catalog.get("items").is_some_and(|table| {
        table.generated.contains("created_at") && table.column_order.is_some()
    }));
    assert!(catalog
        .get("votes")
        .is_some_and(|table| table.column_order.is_none()));
}

#[test]
fn ignores_tables_without_generated_columns_and_blank_extras() {
    let schema = [SqlSchemaFileFacts {
        path: PathBuf::from("schema.sql"),
        tables: vec![SqlCreateTableMetadata {
            table_name: "plain".to_string(),
            columns: vec![plain_col("id")],
        }],
        ..Default::default()
    }];
    let extra = [
        ExtraGeneratedColumn {
            table: String::new(),
            column: "created_at".to_string(),
        },
        ExtraGeneratedColumn {
            table: "votes".to_string(),
            column: String::new(),
        },
    ];
    assert!(
        catalog_from_tables(&live_tables(&[&schema[0]], &LiveTables::default()), &extra).is_empty()
    );
}

#[test]
fn stale_extras_that_duplicate_schema_generated_columns() {
    let schema = [SqlSchemaFileFacts {
        path: PathBuf::from("schema.sql"),
        tables: vec![SqlCreateTableMetadata {
            table_name: "items".to_string(),
            columns: vec![plain_col("id"), generated_col("created_at")],
        }],
        ..Default::default()
    }];
    let extra = [ExtraGeneratedColumn {
        table: "items".to_string(),
        column: "created_at".to_string(),
    }];
    let findings = stale_extra_findings_from_tables(
        &live_tables(&[&schema[0]], &LiveTables::default()),
        &extra,
        &crate::codebase::rules::config_diagnostic::ConfigAnchor::fallback(),
    );
    assert_eq!(findings.len(), 1);
    assert!(findings[0].message.contains("items.created_at"));
}

#[test]
fn legacy_supplied_facts_keep_alter_column_support() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/alter-trigger",
    );
    let sql = std::fs::read_to_string(root.join("schema.sql")).unwrap();
    let mut facts = crate::codebase::postgres::extract_migration_facts(&sql);
    // Programmatic Rust callers may still populate the original aggregate fields.
    facts.table_events.clear();
    facts.table_events_collected = false;
    let catalog = trigger_catalog_from_tables(
        &live_tables(&[&facts], &LiveTables::default()),
        &["updated_at".into()],
    );
    assert!(catalog
        .get("orders")
        .is_some_and(|table| table.generated.contains("updated_at")));
    assert!(catalog
        .get("external_orders")
        .is_some_and(|table| table.column_order.is_none()));
}

#[test]
fn cascade_drop_column_clears_known_order_while_plain_drop_keeps_order() {
    let sql = "\
CREATE TABLE plain_drop (id int, a int, g int GENERATED ALWAYS AS (id + 1) STORED, note text);
ALTER TABLE plain_drop DROP COLUMN a;
CREATE TABLE cascade_drop (id int, a int, g int GENERATED ALWAYS AS (a + 1) STORED, note text);
ALTER TABLE cascade_drop DROP COLUMN a CASCADE;";
    let facts = crate::codebase::postgres::extract_migration_facts(sql);
    let tables = live_tables(&[&facts], &LiveTables::default());
    let catalog = catalog_from_tables(&tables, &[]);
    assert_eq!(
        catalog.get("plain_drop").unwrap().column_order.as_deref(),
        Some(&["id".to_string(), "g".to_string(), "note".to_string()][..])
    );
    assert!(catalog.get("cascade_drop").is_none());
    assert!(!tables["cascade_drop"].is_complete());
}

#[test]
fn unqualified_alter_does_not_remove_catalog_generated_column_when_migration_adds_peer_schema() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/catalog-generated-identity",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog =
        crate::codebase::postgres::SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let migration = "\
CREATE TABLE other_schema.ordered_items (id integer);
ALTER TABLE ordered_items ADD COLUMN derived integer GENERATED ALWAYS AS (id + 1) STORED;";
    let facts = crate::codebase::postgres::extract_migration_facts(migration);
    let baseline = super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    assert!(
        baseline
            .get("ordered_items")
            .unwrap()
            .columns
            .iter()
            .any(|column| column.name == "derived" && column.generated),
        "ambiguous unqualified ALTER must not strip catalog generated column"
    );
}

#[test]
fn guarded_qualified_create_keeps_unqualified_alter_from_stripping_catalog_generated_column() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/catalog-generated-identity",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog =
        crate::codebase::postgres::SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let migration = "\
CREATE TABLE IF NOT EXISTS other_schema.ordered_items (id integer);
ALTER TABLE ordered_items ADD COLUMN derived integer GENERATED ALWAYS AS (id + 1) STORED;";
    let facts = crate::codebase::postgres::extract_migration_facts(migration);
    let baseline = super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    assert!(
        baseline
            .get("ordered_items")
            .unwrap()
            .columns
            .iter()
            .any(|column| column.name == "derived" && column.generated),
        "guarded qualified peer must keep unqualified ALTER from stripping catalog column"
    );
    let live = live_tables(&[&facts], &baseline);
    assert!(
        live.get("ordered_items")
            .unwrap()
            .columns
            .iter()
            .any(|column| column.name == "derived" && column.generated),
    );
}

#[test]
fn drop_and_readd_appends_column_at_end_while_preserving_unaffected_catalog_order() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/catalog-generated-identity",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog =
        crate::codebase::postgres::SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let migration = "\
ALTER TABLE ordered_items DROP COLUMN derived;
ALTER TABLE ordered_items ADD COLUMN note text;
ALTER TABLE ordered_items ADD COLUMN derived integer GENERATED ALWAYS AS (id + 1) STORED;";
    let facts = crate::codebase::postgres::extract_migration_facts(migration);
    let baseline = super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    let tables = live_tables(&[&facts], &baseline);
    let generated = catalog_from_tables(&tables, &[]);
    assert_eq!(
        generated.get("ordered_items").unwrap().column_order.as_deref(),
        Some(&[
            "id".to_string(),
            "note".to_string(),
            "extra".to_string(),
            "derived".to_string(),
        ][..])
    );
}

#[test]
fn readd_after_drop_keeps_order_unknown_while_guarded_column_is_pending() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-explicit-columns/fixture/catalog-generated-identity",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog =
        crate::codebase::postgres::SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let pending_guard = "\
ALTER TABLE ordered_items DROP COLUMN extra;
ALTER TABLE ordered_items ADD COLUMN extra text;
ALTER TABLE ordered_items ADD COLUMN IF NOT EXISTS derived integer GENERATED ALWAYS AS (id + 1) STORED;";
    let facts = crate::codebase::postgres::extract_migration_facts(pending_guard);
    let baseline = super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    let tables = live_tables(&[&facts], &baseline);
    let generated = catalog_from_tables(&tables, &[]);
    assert!(
        generated.get("ordered_items").unwrap().column_order.is_none(),
        "re-adding a dropped column while a guarded column is pending leaves relative order unknown"
    );

    let resolved_guard = "\
ALTER TABLE ordered_items DROP COLUMN extra;
ALTER TABLE ordered_items ADD COLUMN IF NOT EXISTS derived integer GENERATED ALWAYS AS (id + 1) STORED;
ALTER TABLE ordered_items ADD COLUMN extra text;";
    let facts = crate::codebase::postgres::extract_migration_facts(resolved_guard);
    let baseline = super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    let tables = live_tables(&[&facts], &baseline);
    let generated = catalog_from_tables(&tables, &[]);
    assert_eq!(
        generated.get("ordered_items").unwrap().column_order.as_deref(),
        Some(&[
            "id".to_string(),
            "derived".to_string(),
            "note".to_string(),
            "extra".to_string(),
        ][..])
    );
}

#[test]
fn guarded_addition_after_drop_does_not_backport_final_generated_status() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/catalog-replay-lifetimes",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog =
        crate::codebase::postgres::SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let migration = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/catalog-replay-lifetimes/guarded-column-lifetime.sql"
    ));
    let mut facts = crate::codebase::postgres::extract_migration_facts(migration);
    facts.path = root.join("migration.sql");
    let baseline = super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    let before_drop = tables_before(&[&facts], &facts.path, 2, 1, &baseline);
    assert!(
        catalog_from_tables(&before_drop, &[])
            .get("ordered_items")
            .is_none(),
        "earlier ordinary incarnation must not inherit generated status from post-drop column"
    );
    let after_all = live_tables(&[&facts], &baseline);
    assert!(catalog_from_tables(&after_all, &[])
        .get("ordered_items")
        .is_some_and(|table| table.generated.contains("derived")));
}

#[test]
fn drop_table_if_exists_pg_temp_keeps_permanent_table_metadata() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/catalog-replay-lifetimes/explicit-temporary-drop.sql"
    ));
    let facts = crate::codebase::postgres::extract_migration_facts(sql);
    let tables = live_tables(&[&facts], &LiveTables::default());
    let generated = catalog_from_tables(&tables, &[]);
    assert!(generated
        .get("items")
        .is_some_and(|table| table.generated.contains("derived")));
}
