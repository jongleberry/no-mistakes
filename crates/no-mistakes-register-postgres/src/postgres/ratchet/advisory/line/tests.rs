use super::line_digest;
use crate::postgres::{prepared::PreparationError, ratchet::native};
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn line_digest_handles_missing_error_and_out_of_bounds_statement_offsets() {
    let path = PathBuf::from("/repo/db/query.sql");
    let sql = "SELECT * FROM orders;\n";
    let tokens = lex_native_with_prefix(sql);
    let mut prepared = crate::postgres::prepared::PreparedPostgresFacts::default();
    prepared
        .ratchet_native_files
        .insert(path.clone(), native::prepare(sql, &tokens, false));

    let make_facts = |prepared| {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.postgres_payload = crate::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload();
        __s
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

    let same_line = "SELECT id FROM orders OFFSET 1; SELECT id FROM shipments OFFSET 2;\n";
    let path = PathBuf::from("/repo/db/same-line.sql");
    let tokens = lex_native_with_prefix(same_line);
    let mut prepared = crate::postgres::prepared::PreparedPostgresFacts::default();
    prepared
        .ratchet_native_files
        .insert(path.clone(), native::prepare(same_line, &tokens, false));
    let mut facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.postgres_payload = crate::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload();
        __s
    };
    facts.enable_baseline_sql_gaps();
    let whole_line = line_digest(&path, &facts, 1, None).unwrap();
    let finding = no_mistakes_core::codebase::rules::RuleFinding {
        rule: "postgres-no-offset".into(),
        file: "db/same-line.sql".into(),
        line: 1,
        message: "offset".into(),
        import: None,
        target: Some("offset".into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let mut cursor = 0;
    facts.record_baseline_native_offset(&finding, &path, (1, 23), &mut cursor);
    facts.record_baseline_native_offset(&finding, &path, (2, 1), &mut cursor);
    let statements = &facts.postgres().ratchet_native_files[&path].statements;
    let mut rewind_visits = 0;
    let rewound = super::statement_at_cursor(
        statements,
        (1u64, 1u64).into(),
        &mut cursor,
        Some(&mut rewind_visits),
    );
    assert!(rewound.is_some() && rewind_visits > 0 && cursor == 0);
    let by_offset = facts
        .baseline_sql_gaps
        .as_ref()
        .unwrap()
        .offsets
        .get(&("db/same-line.sql".into(), 1, "offset".into()))
        .map(|set| no_mistakes_core::check_ratchet::fingerprint(set.iter()))
        .unwrap();
    assert_ne!(whole_line, by_offset);
}

#[test]
fn native_finding_outside_the_prepared_statements_has_no_saved_digest() {
    use no_mistakes_core::codebase::rules::RuleFinding;

    let sql = "SELECT e.*, r.* FROM entries e CROSS JOIN records r;";
    let path = PathBuf::from("/repo/db/query.sql");
    let tokens = no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix(sql);
    let mut prepared = crate::postgres::prepared::PreparedPostgresFacts::default();
    prepared
        .ratchet_native_files
        .insert(path.clone(), native::prepare(sql, &tokens, false));
    let mut facts = {
        let mut __s = no_mistakes_core::codebase::check_facts::CheckFactMap::default();
        __s.postgres_payload = crate::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload();
        __s
    };
    facts.enable_baseline_sql_gaps();
    let finding = RuleFinding {
        rule: "postgres-explicit-columns".into(),
        file: "db/query.sql".into(),
        line: 1,
        message: "SELECT e.* reads all columns".into(),
        import: None,
        target: Some("entries".into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let other = RuleFinding {
        message: "SELECT r.* reads all columns".into(),
        target: Some("records".into()),
        ..finding.clone()
    };
    let untargeted = RuleFinding {
        message: "SELECT * reads all columns".into(),
        target: None,
        ..finding.clone()
    };
    let evidence = &facts.baseline_sql_gaps.as_ref().unwrap().native_findings;
    facts.record_baseline_native_finding(&finding, &path, (2, 1));
    assert!(evidence.is_empty());
    facts.record_baseline_native_finding(&finding, &path, (1, 1));
    facts.record_baseline_native_finding(&other, &path, (1, 1));
    facts.record_baseline_native_finding(&untargeted, &path, (1, 1));
    assert_eq!(evidence.len(), 3);
    let digest_for = |item: &RuleFinding| {
        evidence
            .get(&(
                item.rule.clone(),
                item.file.clone(),
                item.line,
                item.message.clone(),
            ))
            .unwrap()[&(1, 1)]
            .clone()
    };
    let (untargeted_cur, untargeted_raw) = digest_for(&untargeted);
    assert_eq!(untargeted_cur, untargeted_raw);
    let (finding_cur, finding_raw) = digest_for(&finding);
    let (other_cur, other_raw) = digest_for(&other);
    assert_ne!(finding_cur, other_cur);
    assert_eq!(finding_raw, other_raw);
}
