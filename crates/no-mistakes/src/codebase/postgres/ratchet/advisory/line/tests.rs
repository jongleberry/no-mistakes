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

#[test]
fn native_finding_outside_the_prepared_statements_has_no_saved_digest() {
    use crate::codebase::rules::RuleFinding;

    let sql = "SELECT * FROM orders;";
    let path = PathBuf::from("/repo/db/query.sql");
    let tokens = no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix(sql);
    let mut prepared = crate::codebase::postgres::prepared::PreparedPostgresFacts::default();
    prepared
        .ratchet_native_files
        .insert(path.clone(), native::prepare(sql, &tokens, false));
    let mut facts = CheckFactMap {
        postgres_payload: crate::codebase::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload(),
        ..Default::default()
    };
    facts.enable_baseline_sql_gaps();
    let finding = RuleFinding {
        rule: "postgres-explicit-columns".into(),
        file: "db/query.sql".into(),
        line: 1,
        message: "SELECT * reads all columns".into(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let evidence = &facts.baseline_sql_gaps.as_ref().unwrap().native_findings;
    facts.record_baseline_native_finding(&finding, &path, (2, 1));
    assert!(evidence.is_empty());
    facts.record_baseline_native_finding(&finding, &path, (1, 1));
    assert_eq!(evidence.len(), 1);
}
