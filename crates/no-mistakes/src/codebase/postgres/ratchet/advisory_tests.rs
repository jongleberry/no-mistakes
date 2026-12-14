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
        None,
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

    assert!(line_digest(&sql_path, &facts, 2, None).is_some());
    assert!(line_digest(&ts_path, &facts, 2, Some((15, 25))).is_some());
    assert!(line_digest(&py_path, &facts, 2, Some((15, 25))).is_some());
    assert!(line_digest(&py_path, &facts, 2, Some((100, 120))).is_none());

    let expected_digest = advisory_digest(&root, &facts, &verdict);
    assert!(expected_digest.is_some());
    let mut backslash_verdict = verdict.clone();
    backslash_verdict.file = r"src\query.ts".to_string();
    assert_eq!(
        advisory_digest(&root, &facts, &backslash_verdict),
        expected_digest
    );
    let mut py_verdict = verdict.clone();
    py_verdict.file = "src/query.py".to_string();
    py_verdict.known_prefix = None;
    let py_digest = advisory_digest(&root, &facts, &py_verdict);
    assert!(py_digest.is_some());
    let mut py_backslash = py_verdict.clone();
    py_backslash.file = r"src\query.py".to_string();
    assert_eq!(advisory_digest(&root, &facts, &py_backslash), py_digest);
    let literal_backslash =
        crate::codebase::ts_resolver::normalize_path(&root.join(r"src/query\daily.ts"));
    let nested_slash =
        crate::codebase::ts_resolver::normalize_path(&root.join("src/query/daily.ts"));
    if literal_backslash != nested_slash {
        let mut lit_pg =
            crate::codebase::postgres::check_analysis::file::PostgresFileFacts::default();
        lit_pg
            .ratchet_calls
            .calls
            .insert((10, 40), "literal-backslash-digest".to_string());
        facts.ts.insert(
            literal_backslash,
            Arc::new(crate::codebase::check_facts::CheckFileFacts {
                postgres_file: lit_pg.into_payload(),
                ..Default::default()
            }),
        );
        let mut nested_pg =
            crate::codebase::postgres::check_analysis::file::PostgresFileFacts::default();
        nested_pg
            .ratchet_calls
            .calls
            .insert((10, 40), "nested-slash-digest".to_string());
        nested_pg
            .ratchet_calls
            .calls
            .insert((50, 70), "nested-only-span-digest".to_string());
        facts.ts.insert(
            nested_slash,
            Arc::new(crate::codebase::check_facts::CheckFileFacts {
                postgres_file: nested_pg.into_payload(),
                ..Default::default()
            }),
        );
        let mut lit_verdict = verdict.clone();
        lit_verdict.file = r"src/query\daily.ts".to_string();
        lit_verdict.known_prefix = None;
        let mut nested_verdict = lit_verdict.clone();
        nested_verdict.file = "src/query/daily.ts".to_string();
        let lit_digest = advisory_digest(&root, &facts, &lit_verdict);
        let nested_digest = advisory_digest(&root, &facts, &nested_verdict);
        assert!(lit_digest.is_some());
        assert!(nested_digest.is_some());
        assert_ne!(lit_digest, nested_digest);
        // Selecting the file by identity before span matching keeps an unmatched
        // span on the literal-backslash file from switching to `src/query/daily.ts`.
        let mut unmatched_span = lit_verdict;
        unmatched_span.span = (50, 70);
        assert!(advisory_digest(&root, &facts, &unmatched_span).is_none());
    }
    let mut overlap_verdict = verdict.clone();
    overlap_verdict.span = (15, 25);
    assert!(advisory_digest(&root, &facts, &overlap_verdict).is_some());

    facts.record_baseline_advisory_owner(
        &verdict,
        (ts_path.clone(), (10, 40), Some(10)),
        "digest-a".to_string(),
        Some("legacy-a".to_string()),
    );
    facts.record_baseline_advisory_owner(
        &verdict,
        (ts_path.clone(), (10, 40), Some(20)),
        "digest-b".to_string(),
        Some("legacy-b".to_string()),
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
