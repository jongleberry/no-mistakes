use super::line_digest;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{prepared::PreparationError, ratchet::native};
use no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn line_digest_handles_missing_error_and_out_of_bounds_statement_offsets() {
    let path = PathBuf::from("/repo/db/query.sql");
    let sql = "SELECT * FROM orders;\n";
    let tokens = lex_native_with_prefix(sql);
    let mut prepared = crate::codebase::postgres::prepared::PreparedPostgresFacts::default();
    prepared
        .ratchet_native_files
        .insert(path.clone(), native::prepare(sql, &tokens, false));

    let make_facts = |prepared| CheckFactMap {
        postgres_payload: crate::codebase::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload(),
        ..Default::default()
    };

    let missing_statements = make_facts(prepared.clone());
    assert!(line_digest(&path, &missing_statements, 1, None, Some(0)).is_some());

    let mut errored_statements = prepared.clone();
    errored_statements.statements.insert(
        path.clone(),
        Err(Arc::new(PreparationError {
            message: "parse failed".into(),
            source_kind: None,
        })),
    );
    assert!(line_digest(&path, &make_facts(errored_statements), 1, None, Some(0)).is_some());

    let mut empty_statements = prepared;
    empty_statements
        .statements
        .insert(path.clone(), Ok(Default::default()));
    assert!(line_digest(&path, &make_facts(empty_statements), 1, None, Some(9)).is_some());
}
