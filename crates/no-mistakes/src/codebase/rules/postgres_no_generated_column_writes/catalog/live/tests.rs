use super::{live_tables, tables_before, LiveTables};
use crate::codebase::postgres::{extract_migration_facts, SchemaCatalog};
use std::path::{Path, PathBuf};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/cascade-columns",
    )
}

#[test]
fn cascade_discards_only_dependent_catalog_placeholders_before_guarded_adds() {
    let root = fixture();
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let mut facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/cascade-columns/catalog-migration.sql"
    )));
    facts.path = root.join("catalog-migration.sql");
    let baseline = super::super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    let dropped = tables_before(&[&facts], &facts.path, 2, 1, &baseline);
    assert!(dropped["items"]
        .columns
        .iter()
        .all(|column| column.name != "g"));
    let replayed = live_tables(&[&facts], &baseline);
    let table = &replayed["items"];
    let columns: Vec<_> = table
        .columns
        .iter()
        .map(|column| (column.name, column.generated))
        .collect();
    assert_eq!(
        columns,
        [("id", false), ("A", false), ("other", true), ("g", false)]
    );
    assert!(!table.has_known_order());
}

#[test]
fn cascade_keeps_dependencies_of_columns_added_by_migrations() {
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/cascade-columns/ddl-migration.sql"
    )));
    let replayed = live_tables(&[&facts], &LiveTables::default());
    let columns: Vec<_> = replayed["items"]
        .columns
        .iter()
        .map(|column| (column.name, column.generated))
        .collect();
    assert_eq!(columns, [("A", false), ("other", true), ("g", false)]);
}

#[test]
fn replay_preserves_generated_guards_across_repeated_and_ambiguous_ddl() {
    let root = fixture();
    let schema = "guarded-replay-schema.json";
    let sources = crate::codebase::rules::source_store_for_files(&[root.join(schema)]);
    let catalog = SchemaCatalog::load(&root, schema, &sources).unwrap();
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/cascade-columns/guarded-replay.sql"
    )));
    let baseline = super::super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    assert_eq!(baseline.len(), 1);
    let replayed = live_tables(&[&facts], &baseline);
    assert!(replayed["app.items"].columns[1].generated);
    assert!(replayed["app.items"].has_known_order());
    assert!(replayed.contains_key("pg_temp.session_items"));
    assert!(!replayed.contains_key("absent_items"));
    for name in ["first_schema.shared_items", "second_schema.shared_items"] {
        assert_eq!(replayed[name].columns[0].name, "id");
    }
}

#[test]
fn baseline_reconstructs_only_the_schema_selected_for_an_unqualified_alter() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/active-ddl-baseline",
    );
    let sources = crate::codebase::rules::source_store_for_files(&[root.join("schema.json")]);
    let catalog = SchemaCatalog::load(&root, "schema.json", &sources).unwrap();
    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/postgres-no-generated-column-writes/unit-fixture/active-ddl-baseline/migration.sql"
    )));
    let baseline = super::super::snapshot::before_migrations(&catalog, &[&facts]).unwrap();
    assert_eq!(baseline["public.invoices"].columns.len(), 1);
    assert!(baseline["audit.invoices"].columns[1].generated);
    let replayed = live_tables(&[&facts], &baseline);
    assert!(replayed["public.invoices"].columns[1].generated);
}

#[test]
fn guarded_cascade_drop_of_absent_column_preserves_complete_and_ordered_flags() {
    let sql = "\
CREATE TABLE items (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
ALTER TABLE items DROP COLUMN IF EXISTS absent CASCADE;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(replayed["items"].has_known_order());
}

#[test]
fn qualified_alter_preserves_ambient_bare_visibility_even_with_peer_schema() {
    let sql = "\
CREATE TABLE items (id int, g int GENERATED ALWAYS AS (id + 1) STORED);
CREATE TABLE audit.items (id int);
ALTER TABLE public.items ADD COLUMN note text;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(replayed["public.items"].visible_by_bare);
    let catalog = super::super::catalog_from_tables(&replayed, &[]);
    assert!(catalog.get("items").is_some_and(|table| table.generated.contains("g")));
}

#[test]
fn skipped_if_exists_qualified_alter_does_not_rekey_or_poison_ambient_bare_table() {
    let sql = "\
CREATE TABLE items (id int, g int);
CREATE TABLE archive.items (id int, g int);
ALTER TABLE IF EXISTS audit.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(!replayed.contains_key("audit.items"));
    let catalog = super::super::catalog_from_tables(&replayed, &[]);
    assert!(catalog.get("items").is_none());
}

#[test]
fn non_public_qualified_alter_preserves_ambient_bare_visibility_with_peer_namesake() {
    let sql = "\
SET search_path TO audit;
CREATE TABLE items (id int);
CREATE TABLE archive.items (id int, g int);
ALTER TABLE audit.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;";
    let facts = extract_migration_facts(sql);
    let replayed = live_tables(&[&facts], &LiveTables::default());
    assert!(replayed["audit.items"].visible_by_bare);
    let catalog = super::super::catalog_from_tables(&replayed, &[]);
    let resolved = catalog.get("items").expect("bare items resolves to audit.items");
    assert_eq!(resolved.name, "audit.items");
    assert!(resolved.generated.contains("g"));
    assert!(catalog.get("archive.items").is_none());

    let ambient_sql = "\
CREATE TABLE items (id int);
CREATE TABLE public.items (id int, g int);
ALTER TABLE audit.items ADD COLUMN g int GENERATED ALWAYS AS (id + 1) STORED;";
    let ambient_facts = extract_migration_facts(ambient_sql);
    let ambient_replayed = live_tables(&[&ambient_facts], &LiveTables::default());
    assert!(!ambient_replayed["audit.items"].visible_by_bare);
    let ambient_catalog = super::super::catalog_from_tables(&ambient_replayed, &[]);
    assert!(ambient_catalog.get("items").is_none());
}
