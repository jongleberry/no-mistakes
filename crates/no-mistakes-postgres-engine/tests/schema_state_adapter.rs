use no_mistakes_postgres_engine::{
    CatalogCoverage, GeneratedKind, RelationKind, SchemaCatalog, SchemaState,
};
use no_mistakes_postgres_sql::extract_migration_facts;
use std::path::{Path, PathBuf};

fn fixture_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/schema-state")
        .join(name)
}

fn load_state(name: &str, rels: &[&str]) -> SchemaState {
    let dir = fixture_dir(name);
    let loaded: Vec<_> = rels
        .iter()
        .map(|rel| {
            let text = std::fs::read_to_string(dir.join(rel)).unwrap();
            let mut facts = extract_migration_facts(&text);
            facts.set_path(PathBuf::from(rel));
            ((*rel).to_string(), facts)
        })
        .collect();
    let refs: Vec<(&str, &_)> = loaded.iter().map(|(p, f)| (p.as_str(), f)).collect();
    SchemaState::from_named_files(&refs)
}

#[test]
fn migration_order_snapshot_pins_number_aware_cmp_sql_rel() {
    // Pass unpadded numeric filenames out of order so the snapshot pins cmp_sql_rel:
    // 1_init.sql -> 2_add_columns.sql -> 10_indexes.sql -> sub/2_child.sql -> sub/10_child_fk.sql.
    let state = load_state(
        "ordered-migrations",
        &[
            "sub/10_child_fk.sql",
            "10_indexes.sql",
            "2_add_columns.sql",
            "sub/2_child.sql",
            "1_init.sql",
        ],
    );
    let summary = serde_json::json!({
        "migrationOrder": state.migration_order,
        "relations": state.relations.iter().map(|((schema, name), rel)| {
            serde_json::json!({
                "schema": schema,
                "name": name,
                "provenance": rel.provenance,
                "columns": rel.columns.iter().map(|c| serde_json::json!({
                    "name": c.name,
                    "dataType": c.data_type,
                    "nullable": c.nullable,
                    "provenance": c.provenance,
                })).collect::<Vec<_>>(),
                "indexes": rel.indexes.keys().collect::<Vec<_>>(),
                "foreignKeys": rel.foreign_keys.keys().collect::<Vec<_>>(),
            })
        }).collect::<Vec<_>>(),
    });
    insta::assert_snapshot!(
        "migration_order_number_aware",
        serde_json::to_string_pretty(&summary).unwrap()
    );
}

#[test]
fn schema_state_adapts_into_schema_catalog() {
    let state = load_state("pg-dump-baseline", &["schema.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("app_diff")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Complete);
    assert_eq!(catalog.declared_schema(), Some("app_diff"));

    let accounts = catalog.table("accounts").unwrap();
    assert_eq!(accounts.relation_kind, RelationKind::Table);
    assert_eq!(accounts.comment.as_deref(), Some("Application accounts"));
    assert_eq!(accounts.primary_key, Some(vec!["id".to_string()]));
    assert_eq!(accounts.columns.len(), 8);
    assert_eq!(accounts.columns[0].ordinal_position, 1);
    assert_eq!(accounts.columns[0].data_type, "integer");
    assert_eq!(accounts.columns[7].generated, Some(GeneratedKind::Stored));
    assert_eq!(accounts.unique_constraints.len(), 1);
    assert_eq!(accounts.check_constraints.len(), 1);

    let orders = catalog.relation("app_diff.orders").unwrap();
    assert_eq!(orders.columns[0].identity.as_deref(), Some("d"));
    assert_eq!(orders.columns[4].name, "Order Note");
    assert_eq!(orders.foreign_keys.len(), 1);
    assert_eq!(orders.foreign_keys[0].referenced_table, "accounts");
    assert_eq!(orders.foreign_keys[0].on_delete, "cascade");
    assert_eq!(orders.indexes.len(), 4);

    // Multi-schema projection with schema=None preserves schema qualification for non-public.
    let multi = SchemaCatalog::from_schema_state(&state, None).unwrap();
    assert!(multi.table("app_diff.accounts").is_some());
    assert!(multi.table("app_diff.orders").is_some());

    // Reserved keywords, mixed-case identifiers, partitions, and inheritance adapt cleanly.
    let edges = load_state("edge-cases", &["02_types_and_alter_variants.sql"]);
    let edge_catalog = SchemaCatalog::from_schema_state(&edges, Some("public")).unwrap();
    let parent = edge_catalog.table("parent_part").unwrap();
    assert_eq!(parent.relation_kind, RelationKind::PartitionedTable);
    let child = edge_catalog.table("child_part").unwrap();
    assert_eq!(child.partition_of.as_deref(), Some("parent_part"));
    let inherited = edge_catalog.table("child_inherit").unwrap();
    assert_eq!(inherited.inherited_from, vec!["type_showcase"]);
    let quoted = edge_catalog.table("\"Order\"").unwrap();
    assert_eq!(quoted.unique_constraints[0].columns, vec!["\"user\""]);
    assert_eq!(edge_catalog.coverage(), CatalogCoverage::Partial);
}

#[test]
fn adapter_marks_catalog_partial_when_schema_state_has_unknown_coverage() {
    let known = load_state("coverage-poisoning", &["01_known_target.sql"]);
    let known_catalog = SchemaCatalog::from_schema_state(&known, Some("public")).unwrap();
    assert_eq!(known_catalog.coverage(), CatalogCoverage::Partial);

    let unknown = load_state(
        "coverage-poisoning",
        &["01_known_target.sql", "02_unknown_target.sql"],
    );
    let unknown_catalog = SchemaCatalog::from_schema_state(&unknown, Some("public")).unwrap();
    assert_eq!(unknown_catalog.coverage(), CatalogCoverage::Partial);

    // Multi-schema (schema=None) foreign keys use the target table's catalog key.
    let multi_state = load_state("edge-cases", &["03_review_regressions.sql"]);
    let multi_catalog = SchemaCatalog::from_schema_state(&multi_state, None).unwrap();
    let audit_orders = multi_catalog.table("audit.orders").unwrap();
    assert_eq!(
        audit_orders.foreign_keys[0].referenced_table,
        "audit.accounts"
    );
    assert_eq!(
        multi_catalog
            .relation(&audit_orders.foreign_keys[0].referenced_table)
            .unwrap()
            .name,
        "audit.accounts"
    );

    // Deferrable unique constraint adapts as non-immediate index (not usable as ON CONFLICT arbiter).
    let defer_state = load_state("edge-cases", &["06_review_round2.sql"]);
    let defer_catalog = SchemaCatalog::from_schema_state(&defer_state, Some("public")).unwrap();
    let defer_tbl = defer_catalog.table("defer_tbl").unwrap();
    let defer_idx = defer_tbl
        .indexes
        .iter()
        .find(|idx| idx.name == "defer_tbl_code_key")
        .unwrap();
    assert!(!defer_idx.immediate);
}
