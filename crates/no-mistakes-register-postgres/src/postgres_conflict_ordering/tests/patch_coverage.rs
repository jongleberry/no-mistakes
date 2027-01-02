use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::postgres::{
    EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlOptions, EmbeddedSqlVariant, SchemaCatalog,
};
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};

fn insert_sql() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/source/conflict-required-preparation.sql");
    std::fs::read_to_string(path).unwrap()
}

fn compiled(unanalyzable_sql: &str) -> super::super::CompiledOptions {
    super::super::compile_options(&super::super::Options {
        schema_catalog_path: "schema.json".to_string(),
        unanalyzable_sql: unanalyzable_sql.to_string(),
        ..Default::default()
    })
    .unwrap()
}

fn call(sql_text: Option<&str>, variants: Vec<EmbeddedSqlVariant>) -> EmbeddedSqlCall {
    EmbeddedSqlCall {
        line: 1,
        sql_text: sql_text.map(str::to_string),
        kind: EmbeddedSqlKind::Inline,
        variants,
        ..Default::default()
    }
}

fn variant(sql: &str) -> EmbeddedSqlVariant {
    EmbeddedSqlVariant {
        invocations: Default::default(),
        lookup_disjoint: false,
        variants_truncated: false,
        poisoned_member: false,
        poisoned_member_position: None,
        closed_domain: false,
        type_annotation: false,
        sql_text: sql.to_string(),
        sql_source_offsets: Default::default(),
        line: 1,
        sql_source_positions: Vec::new(),
        recovered_placeholder_positions: Vec::new(),
        append_sites: Vec::new(),
        first_append_offset: None,
    }
}

fn facts(path: &Path, profile: &EmbeddedSqlOptions, calls: Vec<EmbeddedSqlCall>) -> CheckFactMap {
    let mut facts = CheckFactMap::default();
    facts.postgres_catalogs_mut().insert(
        "schema.json".to_string(),
        Ok(Arc::new(SchemaCatalog::default())),
    );
    let mut file = CheckFileFacts::default();
    file.postgres_mut()
        .embedded_sql
        .push((Arc::new(profile.clone()), {
            let source = std::fs::read_to_string(path).unwrap();
            let mut embedded = crate::postgres::extract_embedded_sql_from_source(
                path,
                &source,
                &EmbeddedSqlOptions::configured("@example/db", &[]),
            );
            assert_eq!(embedded.calls.len(), calls.len());
            embedded.calls = calls;
            embedded.into()
        }));
    facts.ts.insert(path.to_path_buf(), Arc::new(file));
    facts
        .postgres_mut()
        .embedded
        .insert(path, profile, Ok(Arc::new(Vec::new())));
    facts
}

fn scan(
    opts: &super::super::CompiledOptions,
    calls: Vec<EmbeddedSqlCall>,
) -> anyhow::Result<Vec<super::super::RuleFinding>> {
    let fixture = if calls.len() == 1 {
        "ordering-missing-variant.ts"
    } else {
        "ordering-missing-insert.ts"
    };
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/source")
        .join(fixture);
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &path,
    ))));
    let facts = facts(&path, &opts.embedded, calls);
    super::super::scan::scan_with_sources(
        Path::new("."),
        opts,
        std::slice::from_ref(&path),
        &sources,
        &facts,
    )
    .map(no_mistakes_core::codebase::rules::PostgresFindings::finish)
}

#[test]
fn missing_statement_facts_for_an_insert_without_variants() {
    let insert_sql = insert_sql();
    // A text-less call is a chunk boundary. The later insert still has to
    // fail closed when its prepared statement row was not indexed.
    let error = scan(
        &compiled("ignore"),
        vec![call(None, Vec::new()), call(Some(&insert_sql), Vec::new())],
    )
    .expect_err("missing facts");
    let message = error.to_string();
    assert!(
        message.contains("prepared SQL facts are missing"),
        "{message}"
    );
    assert!(!message.contains("variant"), "{message}");
}

#[test]
fn missing_statement_facts_for_an_insert_variant() {
    let insert_sql = insert_sql();
    let error = scan(
        &compiled("ignore"),
        vec![call(Some(&insert_sql), vec![variant(&insert_sql)])],
    )
    .expect_err("missing variant facts");
    assert!(
        error
            .to_string()
            .contains("prepared SQL variant facts are missing"),
        "{error}"
    );
}
