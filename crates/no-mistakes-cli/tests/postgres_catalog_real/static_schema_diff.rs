//! Differential check: apply saved migrations (including a `pg_dump` fixture) to real
//! PostgreSQL, generate the catalog, and compare it with static `SchemaState` -> `SchemaCatalog`.
use super::support::{load_catalog, Database};
use no_mistakes::codebase::postgres::{
    expression_matches, extract_migration_facts, CatalogTable, SchemaCatalog, SchemaState,
};
use no_mistakes_postgres_sql::migration_order::sort_sql_files;
use std::path::{Path, PathBuf};

mod ddl_events;
mod partition_indexes;

fn schema_state_fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/schema-state")
}

fn compare_catalogs(label: &str, live: &SchemaCatalog, static_cat: &SchemaCatalog) {
    let live_names: Vec<&str> = live.tables().map(|t| t.name.as_str()).collect();
    let static_names: Vec<&str> = static_cat.tables().map(|t| t.name.as_str()).collect();
    assert_eq!(static_names, live_names, "{label}: table list mismatch");
    for live_table in live.tables() {
        let static_table = static_cat
            .table(&live_table.name)
            .unwrap_or_else(|| panic!("{label}: missing static table {}", live_table.name));
        compare_tables(label, live_table, static_table);
    }
}

fn compare_tables(label: &str, live: &CatalogTable, static_t: &CatalogTable) {
    let ctx = format!("{label}.{}", live.name);
    assert_eq!(
        static_t.relation_kind, live.relation_kind,
        "{ctx}: relation_kind"
    );
    assert_eq!(static_t.comment, live.comment, "{ctx}: table comment");
    assert_eq!(
        static_t.partition_of, live.partition_of,
        "{ctx}: partition parent"
    );
    assert_eq!(
        static_t.inherited_from, live.inherited_from,
        "{ctx}: inheritance parents"
    );
    let partition_key =
        |key: &no_mistakes::codebase::postgres::PartitionKey| (key.strategy, key.elements.clone());
    assert_eq!(
        static_t.partition_key.as_ref().map(partition_key),
        live.partition_key.as_ref().map(partition_key),
        "{ctx}: partition key"
    );
    assert_eq!(static_t.primary_key, live.primary_key, "{ctx}: primary_key");
    assert_eq!(
        static_t.columns.len(),
        live.columns.len(),
        "{ctx}: column count"
    );
    for (live_col, static_col) in live.columns.iter().zip(&static_t.columns) {
        let col_ctx = format!("{ctx}.{}", live_col.name);
        assert_eq!(static_col.name, live_col.name, "{col_ctx}: name");
        assert_eq!(
            static_col.data_type, live_col.data_type,
            "{col_ctx}: data_type"
        );
        assert_eq!(
            static_col.nullable, live_col.nullable,
            "{col_ctx}: nullable"
        );
        assert_eq!(
            static_col.ordinal_position, live_col.ordinal_position,
            "{col_ctx}: ordinal_position"
        );
        assert_eq!(
            static_col.identity, live_col.identity,
            "{col_ctx}: identity"
        );
        assert_eq!(
            static_col.generated, live_col.generated,
            "{col_ctx}: generated"
        );
        assert_eq!(static_col.comment, live_col.comment, "{col_ctx}: comment");
        assert_eq!(
            static_col.default_expression.is_some(),
            live_col.default_expression.is_some(),
            "{col_ctx}: default presence (static={:?}, live={:?})",
            static_col.default_expression,
            live_col.default_expression
        );
    }
    fn unique_shape(u: &no_mistakes::codebase::postgres::CatalogUnique) -> (&str, &[String]) {
        (&u.name, &u.columns)
    }
    assert_eq!(
        static_t
            .unique_constraints
            .iter()
            .map(unique_shape)
            .collect::<Vec<_>>(),
        live.unique_constraints
            .iter()
            .map(unique_shape)
            .collect::<Vec<_>>(),
        "{ctx}: unique_constraints"
    );
    assert_eq!(
        static_t.foreign_keys, live.foreign_keys,
        "{ctx}: foreign_keys"
    );
    assert_eq!(
        static_t.check_constraints.len(),
        live.check_constraints.len(),
        "{ctx}: check_constraints len"
    );
    for (live_chk, static_chk) in live
        .check_constraints
        .iter()
        .zip(&static_t.check_constraints)
    {
        assert_eq!(static_chk.name, live_chk.name, "{ctx}: check name");
        assert_eq!(
            static_chk.validated, live_chk.validated,
            "{ctx}: check validated"
        );
        fn strip_check(def: &str) -> &str {
            def.strip_prefix("CHECK ").unwrap_or(def)
        }
        assert!(
            expression_matches(
                strip_check(&static_chk.definition),
                strip_check(&live_chk.definition),
                false,
            ),
            "{ctx}: check expr mismatch: static=`{}` live=`{}`",
            static_chk.definition,
            live_chk.definition
        );
    }
    compare_indexes(&ctx, &live.indexes, &static_t.indexes);
}

fn compare_indexes(
    ctx: &str,
    live: &[no_mistakes::codebase::postgres::CatalogIndexInfo],
    static_indexes: &[no_mistakes::codebase::postgres::CatalogIndexInfo],
) {
    assert_eq!(static_indexes.len(), live.len(), "{ctx}: index count");
    for (live_idx, static_idx) in live.iter().zip(static_indexes) {
        let idx_ctx = format!("{ctx}.{}", live_idx.name);
        assert_eq!(static_idx.name, live_idx.name, "{idx_ctx}: name");
        assert_eq!(static_idx.unique, live_idx.unique, "{idx_ctx}: unique");
        assert_eq!(static_idx.primary, live_idx.primary, "{idx_ctx}: primary");
        assert_eq!(
            static_idx.constraint_backed, live_idx.constraint_backed,
            "{idx_ctx}: constraint_backed"
        );
        assert_eq!(
            static_idx.access_method, live_idx.access_method,
            "{idx_ctx}: access_method"
        );
        assert_eq!(
            static_idx.keys.len(),
            live_idx.keys.len(),
            "{idx_ctx}: key count"
        );
        for (live_k, static_k) in live_idx.keys.iter().zip(&static_idx.keys) {
            assert_eq!(static_k.column, live_k.column, "{idx_ctx}: key column");
            assert!(
                expression_matches(&static_k.expression, &live_k.expression, false),
                "{idx_ctx}: key expr mismatch: static=`{}` live=`{}`",
                static_k.expression,
                live_k.expression
            );
        }
        match (&static_idx.predicate, &live_idx.predicate) {
            (Some(s), Some(l)) => assert!(
                expression_matches(s, l, false),
                "{idx_ctx}: predicate mismatch: static=`{s}` live=`{l}`"
            ),
            (None, None) => {}
            other => panic!("{idx_ctx}: predicate presence mismatch: {other:?}"),
        }
    }
}

fn run_differential(label: &str, fixture_subdir: &str, rel_files: &[&str], schema: &str) {
    let Some(database) = Database::create(label) else {
        return;
    };
    let dir = schema_state_fixtures().join(fixture_subdir);
    let mut ordered: Vec<&str> = rel_files.to_vec();
    sort_sql_files(&mut ordered, |rel| (*rel).to_owned());
    for rel in &ordered {
        database.load(&dir.join(rel));
    }
    let live_catalog = generate_catalog(&database, schema);
    let parsed = parse_migrations(&dir, rel_files);
    let pairs: Vec<(&str, &_)> = parsed.iter().map(|(p, f)| (p.as_str(), f)).collect();
    let state = SchemaState::from_named_files(&pairs);
    let static_catalog = project_catalog(label, &state, schema);
    compare_catalogs(label, &live_catalog, &static_catalog);
}

fn generate_catalog(database: &Database, schema: &str) -> SchemaCatalog {
    let out_dir = tempfile::tempdir().unwrap();
    let catalog_path = out_dir.path().join("catalog.json");
    let output = database.generate(schema, None, &catalog_path);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    load_catalog(out_dir.path(), "catalog.json")
}

fn parse_migrations(
    dir: &Path,
    rel_files: &[&str],
) -> Vec<(String, no_mistakes_postgres_sql::SqlSchemaFileFacts)> {
    rel_files
        .iter()
        .map(|rel| {
            let sql = std::fs::read_to_string(dir.join(rel)).unwrap();
            let mut facts = extract_migration_facts(&sql);
            facts.set_path(PathBuf::from(rel));
            ((*rel).to_string(), facts)
        })
        .collect()
}

fn project_catalog(label: &str, state: &SchemaState, schema: &str) -> SchemaCatalog {
    assert!(
        state.opaque_statements.is_empty(),
        "{label}: unexpected opaque statements: {:#?}",
        state.opaque_statements
    );
    SchemaCatalog::from_schema_state(state, Some(schema)).unwrap()
}

#[test]
fn differential_ordered_migrations_match_real_postgres_catalog() {
    run_differential(
        "diff_migrations",
        "differential-migrations",
        &[
            "10_constraints_and_indexes.sql",
            "2_orders.sql",
            "1_accounts.sql",
        ],
        "app_diff",
    );
}

#[test]
fn differential_pg_dump_schema_only_matches_real_postgres_catalog() {
    run_differential(
        "diff_pg_dump",
        "pg-dump-baseline",
        &["schema.sql"],
        "app_diff",
    );
}
