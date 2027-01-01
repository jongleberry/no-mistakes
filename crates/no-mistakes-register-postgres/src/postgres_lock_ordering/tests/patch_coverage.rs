use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::postgres::{EmbeddedSqlCall, EmbeddedSqlOptions};
use no_mistakes_core::codebase::check_facts::{CheckFactMap, CheckFileFacts};
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};

fn compiled() -> super::super::CompiledOptions {
    super::super::compile_options(&super::super::Options::default()).unwrap()
}

fn call(sql: &str) -> EmbeddedSqlCall {
    EmbeddedSqlCall {
        line: 4,
        sql_text: Some(sql.to_string()),
        ..Default::default()
    }
}

fn facts(path: &Path, profile: &EmbeddedSqlOptions, calls: Vec<EmbeddedSqlCall>) -> CheckFactMap {
    let mut facts = CheckFactMap::default();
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

#[test]
fn a_recovered_statement_without_prepared_facts_is_an_error() {
    let opts = compiled();
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/source/ordering-missing-lock.ts");
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &path,
    ))));
    let facts = facts(&path, &opts.policy.embedded, vec![call("SELECT 1")]);
    let error = super::super::scan::scan_with_sources(
        Path::new("."),
        &opts,
        std::slice::from_ref(&path),
        &sources,
        &facts,
    )
    .expect_err("missing prepared facts");
    assert!(
        error.to_string().contains("prepared SQL facts are missing"),
        "{error}"
    );
}
