use super::collect_postgres_facts;
use crate::postgres::{EmbeddedSqlOptions, PostgresSchemaOptions};
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactPlan;
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use std::path::PathBuf;
use std::sync::Arc;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres-facts")
}

fn schema_path(name: &str) -> PathBuf {
    fixture_root().join("schema").join(name)
}

fn embedded_path(name: &str) -> PathBuf {
    fixture_root().join("embedded").join(name)
}

fn store(paths: &[PathBuf]) -> SourceStore {
    SourceStore::new(Arc::new(FileInventory::from_paths(paths)))
}

#[test]
fn collect_postgres_facts_respects_plan_flags() {
    let sql = schema_path("generated-column.sql");
    let ts = embedded_path("string-literal.ts");
    let sources = store(&[sql.clone(), ts.clone()]);
    let files = vec![sql, ts];
    let empty = collect_postgres_facts(
        &fixture_root(),
        &sources,
        &files,
        &CheckFactPlan::default(),
        &PostgresSchemaOptions::default(),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .unwrap();
    assert!(empty.schema.is_empty());
    assert!(empty.embedded.is_empty());

    let both = collect_postgres_facts(
        &fixture_root(),
        &sources,
        &files,
        &CheckFactPlan {
            postgres_schema: true,
            embedded_sql: true,
            ..CheckFactPlan::default()
        },
        &PostgresSchemaOptions::default(),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .unwrap();
    assert_eq!(both.schema.len(), 1);
    assert_eq!(both.embedded.len(), 1);

    let statements = collect_postgres_facts(
        &fixture_root(),
        &sources,
        &files,
        &CheckFactPlan {
            postgres_dml: true,
            ..CheckFactPlan::default()
        },
        &PostgresSchemaOptions::default(),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .unwrap();
    assert!(!statements.statements.is_empty());
}

#[test]
fn embedded_insert_lines_are_rebased_to_the_call_site() {
    let ts = embedded_path("inline-insert.ts");
    let sources = store(std::slice::from_ref(&ts));
    let facts = collect_postgres_facts(
        &fixture_root(),
        &sources,
        std::slice::from_ref(&ts),
        &CheckFactPlan {
            postgres_dml: true,
            ..CheckFactPlan::default()
        },
        &PostgresSchemaOptions::default(),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .unwrap();
    let insert = facts
        .statements
        .iter()
        .find_map(|file| file.inserts.first())
        .expect("insert fact");
    assert!(insert.line >= 4, "{}", insert.line);
}

#[test]
fn composed_insert_lines_are_rebased_to_the_declaration() {
    let ts = embedded_path("composed-insert.ts");
    let sources = store(std::slice::from_ref(&ts));
    let facts = collect_postgres_facts(
        &fixture_root(),
        &sources,
        std::slice::from_ref(&ts),
        &CheckFactPlan {
            postgres_dml: true,
            ..CheckFactPlan::default()
        },
        &PostgresSchemaOptions::default(),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .unwrap();
    let file = facts
        .statements
        .iter()
        .find(|file| !file.inserts.is_empty())
        .expect("composed insert facts");
    assert_eq!(file.origin_line, 3);
    assert!(file.inserts[0].line >= 3, "{}", file.inserts[0].line);
}

#[test]
fn prepared_schema_projection_borrows_request_owned_metadata() {
    let root = fixture_root();
    let paths = vec![schema_path("generated-column.sql")];
    let sources = Arc::new(store(&paths));
    let facts =
        no_mistakes_core::codebase::check_facts::collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            paths.clone(),
            Vec::new(),
            CheckFactPlan {
                postgres_schema: true,
                postgres_sql_include: vec!["schema/*.sql".to_owned()],
                ..Default::default()
            },
            None,
            Arc::clone(&sources),
        );
    let selected = super::collect_prepared_schema_facts(
        &root,
        &paths,
        &PostgresSchemaOptions {
            sql_include: vec!["schema/*.sql".to_owned()],
        },
        &facts,
    )
    .unwrap();
    // Identity matters: a deep clone would retain values but repeat per-rule allocations.
    assert!(std::ptr::eq(
        selected[0],
        facts.postgres_schema_file(&paths[0]).unwrap()
    ));
    assert_eq!(sources.physical_read_count(), 1);
}

#[test]
fn direct_collection_omits_bounds_until_the_plan_requests_them() {
    let ts = embedded_path("string-literal.ts");
    let sources = store(std::slice::from_ref(&ts));
    let mut plan = CheckFactPlan {
        postgres_dml: true,
        ..Default::default()
    };
    let baseline = collect_postgres_facts(
        &fixture_root(),
        &sources,
        std::slice::from_ref(&ts),
        &plan,
        &PostgresSchemaOptions::default(),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .unwrap();
    assert!(!baseline.statements.is_empty());
    assert!(baseline
        .statements
        .iter()
        .all(|facts| facts.bounds.is_empty()));
    plan.postgres_bounds = true;
    let mut enabled = collect_postgres_facts(
        &fixture_root(),
        &sources,
        std::slice::from_ref(&ts),
        &plan,
        &PostgresSchemaOptions::default(),
        &EmbeddedSqlOptions::configured("@example/db", &[]),
    )
    .unwrap();
    assert!(enabled
        .statements
        .iter()
        .any(|facts| !facts.bounds.is_empty()));
    for facts in &mut enabled.statements {
        facts.bounds.clear();
    }
    assert_eq!(enabled.statements, baseline.statements);
    assert_eq!(sources.physical_read_count(), 1);
}
