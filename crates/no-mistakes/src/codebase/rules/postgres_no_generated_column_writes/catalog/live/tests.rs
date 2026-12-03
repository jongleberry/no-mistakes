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
    let replayed = live_tables(&[&facts], &LiveTables::new());
    let columns: Vec<_> = replayed["items"]
        .columns
        .iter()
        .map(|column| (column.name, column.generated))
        .collect();
    assert_eq!(columns, [("A", false), ("other", true), ("g", false)]);
}
