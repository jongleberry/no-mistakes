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
    assert!(line_digest(&path, &missing_statements, 1, None).is_some());

    let mut errored_statements = prepared.clone();
    errored_statements.statements.insert(
        path.clone(),
        Err(Arc::new(PreparationError {
            message: "parse failed".into(),
            source_kind: None,
        })),
    );
    assert!(line_digest(&path, &make_facts(errored_statements), 1, None).is_some());

    let mut empty_statements = prepared;
    empty_statements
        .statements
        .insert(path.clone(), Ok(Default::default()));
    assert!(line_digest(&path, &make_facts(empty_statements), 1, None).is_some());
}

#[test]
fn native_offset_statement_cursor_visits_grow_linearly() {
    let measure = |count: usize| {
        let sql: String = (1..=count)
            .map(|index| format!("SELECT id FROM orders OFFSET {index};\n"))
            .collect();
        let tokens = lex_native_with_prefix(&sql);
        let prepared = native::prepare(&sql, &tokens, false);
        assert_eq!(prepared.statements.len(), count);
        let mut cursor = 0;
        let mut visits = 0;
        for line in 1..=count {
            let point = (line as u64, 24u64).into();
            let hit = super::statement_at_cursor(
                &prepared.statements,
                point,
                &mut cursor,
                Some(&mut visits),
            );
            assert!(hit.is_some(), "statement at line {line} should match");
        }
        visits
    };
    let small = measure(10);
    let medium = measure(40);
    let large = measure(160);
    assert!(small <= 20, "small={small}");
    assert!(medium <= 80, "medium={medium}");
    assert!(large <= 320, "large={large}");
    assert_eq!(medium - small, 60);
    assert_eq!(large - medium, 240);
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
