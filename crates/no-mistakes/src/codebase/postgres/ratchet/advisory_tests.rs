use super::*;
use crate::codebase::postgres::prepared::PreparedPostgresFacts;
use crate::codebase::postgres::verdict::SqlVerdictStatus;
use crate::codebase::postgres::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlOptions, EmbeddedSqlVariant,
};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn advisory_digests_cover_native_non_ts_multi_sink_and_overlap_paths() {
    let root = PathBuf::from("/repo");
    let sql_path = root.join("db/query.sql");
    let py_path = root.join("src/query.py");
    let ts_path = root.join("src/query.ts");
    let profile = EmbeddedSqlOptions {
        import_specifier: "psycopg".to_string(),
        executor_names: vec!["execute".to_string()],
        ..Default::default()
    };

    let mut prepared = PreparedPostgresFacts::default();
    let native_sql =
        "SELECT id FROM users;\nSELECT id FROM orders OFFSET 5; SELECT id FROM items;\n";
    let tokens =
        no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix(native_sql);
    prepared.ratchet_native_files.insert(
        sql_path.clone(),
        super::super::native::prepare(native_sql, &tokens, false),
    );
    let parsed_stmt = crate::codebase::postgres::extract_sql_statement_facts(native_sql);
    prepared
        .statements
        .insert(sql_path.clone(), Ok(Arc::new(vec![parsed_stmt])));
    let non_ts_call = EmbeddedSqlCall {
        callee: "execute".to_string(),
        line: 2,
        execution_range: (10, 40),
        sql_text: Some("SELECT id FROM items OFFSET 5".to_string()),
        ..Default::default()
    };
    prepared
        .ratchet_non_ts
        .insert((py_path.clone(), profile.clone()));
    prepared.non_ts_embedded.insert(
        (py_path.clone(), profile.clone()),
        Arc::new(EmbeddedSqlFileFacts {
            path: py_path.clone(),
            call_spans: vec![(10, 40)],
            calls: vec![non_ts_call.clone()],
            ..Default::default()
        }),
    );

    let mut facts = CheckFactMap {
        postgres_payload: crate::codebase::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload(),
        ..Default::default()
    };
    let mut ts_file = crate::codebase::check_facts::CheckFileFacts::default();
    let mut pg_file = crate::codebase::postgres::check_analysis::file::PostgresFileFacts::default();
    pg_file
        .ratchet_calls
        .calls
        .insert((10, 40), "ts-call-digest".to_string());
    pg_file.embedded_sql.push((
        profile.clone(),
        EmbeddedSqlFileFacts {
            path: ts_path.clone(),
            call_spans: vec![(10, 40)],
            calls: vec![non_ts_call.clone()],
            ..Default::default()
        },
    ));
    ts_file.postgres_file = pg_file.into_payload();
    facts.ts.insert(ts_path.clone(), Arc::new(ts_file));

    let verdict = SqlObligationVerdict {
        profile: profile.clone(),
        rule: "postgres-no-offset".to_string(),
        application: None,
        subcheck: "offset".to_string(),
        file: "src/query.ts".to_string(),
        span: (10, 40),
        status: SqlVerdictStatus::Violation,
        advisory: true,
        evidence: None,
        known_prefix: Some("SELECT id FROM users".to_string()),
        helper_lines: Vec::new(),
        residual_reasons: Vec::new(),
    };
    facts.record_baseline_advisory_owner(
        &verdict,
        (ts_path.clone(), (10, 40), None),
        "ignored-when-disabled".to_string(),
    );
    facts.enable_baseline_sql_gaps();
    assert!(facts.baseline_advisory_owners(&verdict).is_empty());

    assert!(facts
        .baseline_native_statement(&root.join("missing.sql"), (1, 1))
        .is_none());
    assert!(facts.baseline_native_statement(&sql_path, (1, 1)).is_some());
    assert!(facts
        .baseline_native_statement(&sql_path, (99, 1))
        .is_none());

    let whole_line = line_digest(&sql_path, &facts, 2, None).unwrap();
    let offset_finding = crate::codebase::rules::RuleFinding {
        rule: "postgres-no-offset".into(),
        file: "db/query.sql".into(),
        line: 2,
        message: "offset".into(),
        import: None,
        target: Some("offset".into()),
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    };
    let mut cursor = 0;
    facts.record_baseline_native_offset(&offset_finding, &sql_path, (2, 23), &mut cursor);
    let by_offset = facts
        .baseline_sql_gaps
        .as_ref()
        .unwrap()
        .offsets
        .get(&("db/query.sql".into(), 2, "offset".into()))
        .map(|set| crate::check_ratchet::fingerprint(set.iter()))
        .unwrap();
    assert_ne!(whole_line, by_offset);
    assert!(line_digest(&ts_path, &facts, 2, Some((15, 25))).is_some());
    assert!(line_digest(&py_path, &facts, 2, Some((15, 25))).is_some());
    assert!(line_digest(&py_path, &facts, 2, Some((100, 120))).is_none());

    assert!(advisory_digest(&root, &facts, &verdict).is_some());
    let mut overlap_verdict = verdict.clone();
    overlap_verdict.span = (15, 25);
    assert!(advisory_digest(&root, &facts, &overlap_verdict).is_some());

    facts.record_baseline_advisory_owner(
        &verdict,
        (ts_path.clone(), (10, 40), Some(10)),
        "digest-a".to_string(),
    );
    facts.record_baseline_advisory_owner(
        &verdict,
        (ts_path.clone(), (10, 40), Some(20)),
        "digest-b".to_string(),
    );
    let owners = facts.baseline_advisory_owners(&verdict);
    assert_eq!(owners.len(), 2);
    assert_eq!(owners[0].1, "digest-a");
    assert_eq!(owners[1].1, "digest-b");

    let mut variant_call = non_ts_call;
    variant_call.variants.push(EmbeddedSqlVariant {
        sql_text: "SELECT id FROM archived_items".to_string(),
        sql_source_offsets: Default::default(),
        invocations: Default::default(),
        line: 2,
        sql_source_positions: Vec::new(),
        recovered_placeholder_positions: Vec::new(),
        append_sites: Vec::new(),
        first_append_offset: None,
        variants_truncated: false,
        closed_domain: false,
        type_annotation: false,
    });
    assert!(call_digest(
        &ts_path,
        &facts,
        (10, 40),
        Some(((10, 40), &variant_call)),
        None
    )
    .is_some());
    assert!(call_digest(&ts_path, &facts, (99, 120), None, None).is_none());

    let mut fallback_pg =
        crate::codebase::postgres::check_analysis::file::PostgresFileFacts::default();
    fallback_pg
        .ratchet_profiles
        .insert(profile.clone(), (true, true));
    fallback_pg.embedded_sql.push((
        profile,
        EmbeddedSqlFileFacts {
            path: ts_path.clone(),
            call_spans: vec![(0, 14)],
            calls: vec![EmbeddedSqlCall {
                callee: "execute".to_string(),
                kind: crate::codebase::postgres::EmbeddedSqlKind::Dynamic,
                line: 1,
                execution_range: (0, 14),
                sql_text: None,
                ..Default::default()
            }],
            ..Default::default()
        },
    ));
    let fallback_file = crate::codebase::check_facts::CheckFileFacts {
        postgres_file: fallback_pg.into_payload(),
        ..Default::default()
    };
    let mut fallback_facts = CheckFactMap::default();
    fallback_facts.enable_baseline_sql_gaps();
    let missing = PathBuf::from("/repo/src/missing.ts");
    fallback_facts.ts.insert(missing, Arc::new(fallback_file));
    let collected = super::super::collect(
        &root,
        &crate::codebase::rules::source_store_for_files(&[]),
        &fallback_facts,
    );
    assert_eq!(collected.len(), 1);
    assert_eq!(collected[0].file, "src/missing.ts");
}
