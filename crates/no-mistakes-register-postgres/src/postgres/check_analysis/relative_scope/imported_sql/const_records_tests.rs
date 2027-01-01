use super::project;
use super::tests::{prepared_in, resolver};
use crate::postgres::EmbeddedSqlOptions;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::sql_source_prerequisites::{
    SqlProjection, SqlSourceKey,
};
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

fn fixture_root() -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-sql-statement-policy/issue-8401/fixture"),
    )
}

fn options() -> EmbeddedSqlOptions {
    let mut opts = EmbeddedSqlOptions::configured("@example/db", &[]);
    opts.executor_type_names = vec!["TransactionQuery".into()];
    opts
}

#[test]
fn imported_const_records_expand_all_supported_forms_and_keep_correlations() {
    let mut files = prepared_in(&fixture_root(), &["mts"], options());
    let calls_count = Mutex::new(BTreeMap::new());
    let resolve = resolver(&files, &calls_count);
    project(&mut files, resolve);
    let clean = files
        .iter()
        .find(|(path, _)| path.ends_with("src/queries/clean.mts"))
        .expect("clean.mts")
        .1;
    let calls = &clean.postgres().embedded_sql[0].1.calls;
    assert_eq!(calls.len(), 16, "{calls:#?}");
    for (index, call) in calls.iter().enumerate() {
        assert!(
            !call.is_unanalyzable(),
            "call #{index} should expand: {call:#?}"
        );
        let mut variants: Vec<&str> = call.variants.iter().map(|v| v.sql_text.as_str()).collect();
        variants.sort_unstable();
        if index == 14 {
            assert_eq!(
                variants,
                [
                    "SELECT alpha_id FROM alpha_accounts WHERE user_id = $1",
                    "SELECT beta_id FROM beta_accounts WHERE user_id = $1",
                ],
                "correlated fields must produce 2 statements, not 4"
            );
        } else {
            assert_eq!(
                variants,
                [
                    "SELECT 1 FROM alpha_accounts WHERE user_id = $1",
                    "SELECT 1 FROM beta_accounts WHERE user_id = $1",
                ],
                "call #{index}"
            );
        }
    }
}

#[test]
fn imported_const_record_counterexamples_stay_unexpanded() {
    let mut files = prepared_in(&fixture_root(), &["mts"], options());
    let calls_count = Mutex::new(BTreeMap::new());
    let resolve = resolver(&files, &calls_count);
    project(&mut files, resolve);
    let neg = files
        .iter()
        .find(|(path, _)| path.ends_with("src/queries/counterexamples.mts"))
        .expect("counterexamples.mts")
        .1;
    let calls = &neg.postgres().embedded_sql[0].1.calls;
    assert_eq!(calls.len(), 23, "{calls:#?}");
    for (index, call) in calls.iter().enumerate() {
        assert!(
            call.is_unanalyzable(),
            "counterexample #{index} must stay unanalyzable: {call:#?}"
        );
        assert!(
            call.variants.is_empty()
                || call
                    .variants
                    .iter()
                    .all(|v| v.sql_text.contains("sql_placeholder")),
            "counterexample #{index} must not partially expand: {call:#?}"
        );
    }
}

#[test]
fn parse_failed_record_exporter_stays_unexpanded_and_records_prerequisite_failure() {
    let mut files = prepared_in(&fixture_root(), &["mts"], options());
    let exporter = files
        .keys()
        .find(|path| path.ends_with("src/records/tables.mts"))
        .unwrap()
        .clone();
    Arc::make_mut(&mut files.get_mut(&exporter).unwrap().ts).fatal_parse_error = true;
    files
        .get_mut(&exporter)
        .unwrap()
        .postgres_mut()
        .embedded_mut(0)
        .exported_const_records
        .clear();
    let calls_count = Mutex::new(BTreeMap::new());
    let resolve = resolver(&files, &calls_count);
    project(&mut files, resolve);
    let clean = files
        .iter()
        .find(|(path, _)| path.ends_with("src/queries/clean.mts"))
        .expect("clean.mts")
        .1;
    assert!(clean.postgres().embedded_sql[0].1.calls[0].is_unanalyzable());
    let key = SqlSourceKey::profile(SqlProjection::Embedded, &clean.postgres().embedded_sql[0].0);
    assert!(clean
        .sql_source_prerequisites
        .failures(&key)
        .any(|path| path == &exporter));
}

#[test]
fn imported_const_record_projection_parses_each_file_once() {
    let saved = fixture_root();
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&saved);
    let root = normalize_path(fixture.path());
    let paths = [
        "src/queries/clean.mts",
        "src/records/tables.mts",
        "src/records/barrel.mts",
    ]
    .map(|rel| normalize_path(&root.join(rel)));
    let opts = options();
    no_mistakes_core::ast::begin_parse_count(&root);
    let facts = collect_check_facts(
        &root,
        paths.to_vec(),
        CheckFactPlan {
            embedded_sql: true,
            embedded_sql_options: vec![opts.clone()],
            ..Default::default()
        },
    );
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    for path in &paths {
        assert_eq!(counts.get(path), Some(&1), "{counts:#?}");
    }
    let calls = &facts.embedded_sql(&paths[0], &opts).unwrap().calls;
    assert!(!calls[0].is_unanalyzable(), "{calls:#?}");
}

#[test]
fn string_field_escapes_stay_expandable_while_object_escapes_and_cross_alias_writes_abstain() {
    let mut files = prepared_in(&fixture_root(), &["mts"], options());
    let calls_count = Mutex::new(BTreeMap::new());
    let resolve = resolver(&files, &calls_count);
    project(&mut files, resolve);

    let clean = files
        .iter()
        .find(|(path, _)| path.ends_with("src/queries/escapes-clean.mts"))
        .expect("escapes-clean.mts")
        .1;
    let clean_calls = &clean.postgres().embedded_sql[0].1.calls;
    assert_eq!(clean_calls.len(), 13, "{clean_calls:#?}");
    for (index, call) in clean_calls.iter().enumerate() {
        assert!(
            !call.is_unanalyzable(),
            "escapes-clean call #{index} must expand: {call:#?}"
        );
        let mut variants: Vec<&str> = call.variants.iter().map(|v| v.sql_text.as_str()).collect();
        variants.sort_unstable();
        assert_eq!(
            variants,
            [
                "SELECT 1 FROM alpha_accounts WHERE user_id = $1",
                "SELECT 1 FROM beta_accounts WHERE user_id = $1",
            ],
            "escapes-clean call #{index}"
        );
    }

    let abstain = files
        .iter()
        .find(|(path, _)| path.ends_with("src/queries/escapes-abstain.mts"))
        .expect("escapes-abstain.mts")
        .1;
    let abstain_calls = &abstain.postgres().embedded_sql[0].1.calls;
    assert_eq!(abstain_calls.len(), 28, "{abstain_calls:#?}");
    for (index, call) in abstain_calls.iter().enumerate() {
        assert!(
            call.is_unanalyzable(),
            "escapes-abstain call #{index} must stay unanalyzable: {call:#?}"
        );
    }
}
