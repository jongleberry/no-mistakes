use super::*;
use crate::codebase::{
    check_facts::CheckFactPlan, postgres::check_analysis, rules::source_store_for_files,
};
use std::path::PathBuf;

#[test]
fn baseline_ratchet_keeps_selected_sql_read_failures_incomplete() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline/current");
    let unavailable = root.join("db/unavailable.sql");
    let mut facts = CheckFactMap {
        files: vec![root.join("db/broken.sql"), unavailable.clone()],
        ..Default::default()
    };
    let sources = source_store_for_files(&facts.files);
    let rule = serde_yaml::from_str("rule: postgres-lock-reason\nscope: repository\n").unwrap();
    let includes = vec!["db/*.sql".to_string()];
    let scope = crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope::new(
        "postgres-lock-reason",
        &includes,
        &root,
        &Default::default(),
        &rule,
    )
    .unwrap();
    let plan = CheckFactPlan {
        baseline_ratchet: true,
        postgres_schema: true,
        postgres_dml: true,
        postgres_sql_include: includes,
        postgres_native_ratchet_scopes: std::sync::Arc::new(vec![scope]),
        ..Default::default()
    };
    facts.postgres_payload = check_analysis::prepare(&root, &sources, &plan, &facts);
    let failures = input_failures(&facts);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert_eq!(failures[0].file.as_ref(), Some(&unavailable));
    assert!(failures[0]
        .message
        .contains("failed to collect PostgreSQL facts"));
}

#[test]
fn prepare_handles_empty_tokens_and_sql_comment_exemptions() {
    let empty_fail = prepare("", &[], true);
    assert!(empty_fail.statements.is_empty());

    let source = "-- no-mistakes-unanalyzable: migration syntax\nSELECT FROM ;\nSELECT 1; -- no-mistakes-unanalyzable: inline\n/* -- no-mistakes-unanalyzable: block */\n-- plain comment\n";
    let tokens = no_mistakes_postgres_sql::parse::fingerprint_text::lex_native_with_prefix(source);
    let prepared = prepare(source, &tokens, true);
    assert_eq!(
        prepared.reasons.get(&2).map(String::as_str),
        Some("migration syntax")
    );
    assert_eq!(prepared.reasons.get(&3).map(String::as_str), Some("inline"));
    assert!(!prepared.reasons.contains_key(&4));
    assert!(!prepared.reasons.contains_key(&5));
    assert!(!prepared.reasons.contains_key(&6));
}

#[test]
fn collect_ignores_unscoped_files_and_err_entries() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check-baseline/current");
    let skipped = root.join("db/skipped.sql");
    let failed = root.join("db/missing.sql");
    let err = std::sync::Arc::new(crate::codebase::postgres::prepared::PreparationError {
        message: "read err".into(),
        source_kind: Some(std::io::ErrorKind::NotFound),
    });
    let mut prepared = crate::codebase::postgres::prepared::PreparedPostgresFacts::default();
    prepared.schema.insert(skipped.clone(), Err(err.clone()));
    prepared.schema.insert(failed.clone(), Err(err.clone()));
    prepared.statements.insert(skipped, Err(err.clone()));
    prepared.statements.insert(failed.clone(), Err(err));
    prepared
        .ratchet_native_files
        .insert(failed, prepare("", &[], false));
    let facts = CheckFactMap {
        postgres_payload: crate::codebase::postgres::check_analysis::map::PostgresMapFacts {
            prepared,
            ..Default::default()
        }
        .into_payload(),
        ..Default::default()
    };
    assert!(collect(&root, &facts).is_empty());
}
