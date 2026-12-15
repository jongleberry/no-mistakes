use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};
use std::path::Path;

fn replay(file: &str) -> SchemaState {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let root = RepoPath::parse(
        "test-cases/codebase-analysis/postgres-catalog-supplement/fixture/generated-primary-names",
    )
    .unwrap()
    .to_os_path(workspace);
    let sql = std::fs::read_to_string(root.join(file)).unwrap();
    let facts = extract_migration_facts(&sql);
    SchemaState::from_named_files(&[(file, &facts)])
}

#[test]
fn exact_constraint_rename_keeps_the_generated_primary_key() {
    let state = replay("rename.sql");
    let table = state.relation("glaze", "glazes").unwrap();
    assert_eq!(table.primary_key.as_ref().unwrap().name, "glazes_pkey");
    assert!(table.coverage.primary_key_proven());
    assert_eq!(
        table.unique_constraints["glazes_pigment_key"].columns,
        ["pigment"]
    );
    assert!(table.indexes["glazes_pigment_key"].constraint_backed);
    assert!(!table.indexes.contains_key("glazes_pkey2"));
}

#[test]
fn drop_after_the_first_free_suffix_keeps_primary_key_evidence() {
    let state = replay("drop.sql");
    let table = state.relation("firing", "kilns").unwrap();
    assert_eq!(table.primary_key.as_ref().unwrap().columns, ["id"]);
    assert!(table.coverage.primary_key_proven());
    assert!(table.coverage.columns.is_proven());
}

#[test]
fn ambiguous_partition_primary_key_preserves_authored_foreign_keys() {
    let state = replay("partitions.sql");
    let leaf = state.relation("loom", "wefts_mint").unwrap();
    let inherited = &leaf.foreign_keys["wefts_green_pattern_fk"];
    assert_eq!(inherited.columns, ["id"]);
    assert!(inherited.partition_of.is_some());
    for (table, key) in [
        ("warps_blue", "warps_blue_dye_fk"),
        ("wefts_red", "wefts_red_dye_fk"),
        ("wefts_mint", "wefts_mint_dye_fk"),
    ] {
        let partition = state.relation("loom", table).unwrap();
        assert_eq!(partition.foreign_keys[key].columns, ["dye_id"]);
        assert!(partition.coverage.non_primary_constraints_proven());
        assert!(!partition.coverage.primary_key_proven());
        assert!(!partition.coverage.indexes.is_proven());
    }
}

#[test]
fn dropping_parent_index_removes_the_reused_partition_index() {
    let state = replay("partitions.sql");
    let child = state.relation("loom", "warps_blue").unwrap();
    assert!(!child.indexes.contains_key("warps_blue_dye_idx"));
    let other = state.relation("loom", "wefts_red").unwrap();
    assert!(other.indexes["wefts_red_dye_idx"].proven);
}
