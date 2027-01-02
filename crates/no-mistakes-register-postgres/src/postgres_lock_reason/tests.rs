use super::*;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::config::v2::schema::{RuleDef, RuleSeverity};

pub(super) fn fixture(scenario: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-reason/fixture")
        .join(scenario)
}

#[test]
fn default_severity_is_advisory_and_can_be_raised_to_error() {
    crate::tests::install_for_test();
    let session = AnalysisSession::new(None);
    let advisory = session
        .config(&fixture("advisory"), Some(Path::new(".no-mistakes.yml")))
        .unwrap();
    assert_eq!(advisory.rules[0].severity, RuleSeverity::Advisory);
    assert!(advisory.rule_is_advisory(RULE_ID));

    let error = session
        .config(&fixture("error"), Some(Path::new(".no-mistakes.yml")))
        .unwrap();
    assert_eq!(error.rules[0].severity, RuleSeverity::Error);
    assert!(!error.rule_is_advisory(RULE_ID));
}

#[test]
fn co_demand_with_lock_inventory_shares_one_embedded_sql_profile() {
    crate::tests::install_for_test();
    let root = fixture("co-demand");
    let session = AnalysisSession::new(None);
    let both = session
        .config(&root, Some(Path::new(".no-mistakes.yml")))
        .unwrap();
    let only = session
        .config(&root, Some(Path::new("inventory-only.yml")))
        .unwrap();
    let mut plan_both = no_mistakes_core::codebase::check_facts::CheckFactPlan::default();
    crate::postgres::configure_prepared_postgres_plan(&root, &both, &mut plan_both).unwrap();
    crate::postgres::assign_prepared_embedded_sql_options(&both, &mut plan_both).unwrap();
    let mut plan_only = no_mistakes_core::codebase::check_facts::CheckFactPlan::default();
    crate::postgres::configure_prepared_postgres_plan(&root, &only, &mut plan_only).unwrap();
    crate::postgres::assign_prepared_embedded_sql_options(&only, &mut plan_only).unwrap();
    assert_eq!(plan_both.embedded_sql_options.len(), 1);
    assert_eq!(
        plan_both.embedded_sql_options,
        plan_only.embedded_sql_options
    );
    assert!(plan_both.postgres_lock_inventory);
}

#[test]
fn check_with_files_honors_suppression_and_custom_message_prefix() {
    crate::tests::install_for_test();
    let root = fixture("error");
    let session = AnalysisSession::new(None);
    let mut config = session
        .config(&root, Some(Path::new(".no-mistakes.yml")))
        .unwrap()
        .as_ref()
        .clone();
    config.rules[0].message = Some("[lock-policy]".into());
    let files = vec![root.join("sql/locks.sql"), root.join("src/app.ts")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(findings.len(), 5);
    assert!(findings
        .iter()
        .all(|finding| finding.message.starts_with("[lock-policy]: ")));
}

#[test]
fn co_demand_does_not_repeat_prepared_sql_projections() {
    crate::tests::install_for_test();
    let root = fixture("co-demand");
    let count_projections = |config_file: &str| {
        let observer = no_mistakes_core::diagnostics::InvocationObserver::new(true);
        let report =
            no_mistakes_core::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
                no_mistakes_core::test_support::check_json(serde_json::json!({
                    "root": root,
                    "config": config_file,
                }))
                .unwrap()
            });
        assert!(!report.is_empty());
        observer
            .snapshot()
            .work
            .get("postgres.prepared.statement_projections")
            .copied()
            .unwrap_or(0)
    };
    let only = count_projections("inventory-only.yml");
    let both = count_projections(".no-mistakes.yml");
    assert_eq!(only, 1);
    assert_eq!(both, only);
}

pub(super) fn rule_config(options: serde_json::Value) -> NoMistakesConfig {
    serde_json::from_value(serde_json::json!({
        "rules": [{
            "rule": RULE_ID,
            "scope": "repository",
            "severity": "error",
            "options": options,
        }]
    }))
    .unwrap()
}

#[test]
fn embedded_variants_report_truncated_opaque_and_broken_ts_gaps() {
    crate::tests::install_for_test();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../no-mistakes/fixtures/postgres-lock-inventory-core/variants"),
    );
    let config = rule_config(serde_json::json!({
        "importSpecifier": "@example/db",
        "executorNames": ["query"],
        "unanalyzable": "report",
    }));
    let files = vec![root.join("broken.ts"), root.join("queries.ts")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert!(findings.iter().any(|f| {
        f.file == "broken.ts"
            && f.message
                .contains("TypeScript source could not be analyzed")
    }));
    assert!(findings.iter().any(|f| {
        f.file == "queries.ts"
            && f.message
                .contains("executor SQL alternatives are incomplete")
    }));
    assert!(findings.iter().any(|f| {
        f.file == "queries.ts" && f.message.contains("executor SQL could not be resolved")
    }));
    assert!(findings
        .iter()
        .any(|f| { f.file == "queries.ts" && f.target.as_deref() == Some("for-share") }));
}

#[test]
fn embedded_imported_locks_and_sql_helpers_report_reason_findings() {
    crate::tests::install_for_test();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../no-mistakes/fixtures/postgres-lock-inventory-core/imported"),
    );
    let config = rule_config(serde_json::json!({
        "importSpecifier": "@example/db",
        "executorNames": ["query"],
        "helpers": ["reserveJob"],
        "unanalyzable": "report",
    }));
    let files = vec![
        root.join("queries.mts"),
        root.join("alternatives.mts"),
        root.join("lock-clause.mts"),
    ];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert!(findings
        .iter()
        .any(|f| { f.file == "queries.mts" && f.target.as_deref() == Some("for-update") }));
    assert!(findings
        .iter()
        .any(|f| { f.file == "queries.mts" && f.target.as_deref() == Some("helper") }));
    assert!(findings
        .iter()
        .any(|f| { f.file == "alternatives.mts" && f.target.as_deref() == Some("helper") }));
}

#[test]
fn embedded_routine_and_parse_failure_report_unanalyzable_gaps() {
    crate::tests::install_for_test();
    let routine_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-inventory/fixture/routine");
    let config = rule_config(serde_json::json!({
        "importSpecifier": "@example/db",
        "executorNames": ["query"],
        "unanalyzable": "report",
    }));
    let routine_findings =
        check_with_files(&routine_root, &config, &[routine_root.join("app.ts")]).unwrap();
    assert!(routine_findings.iter().any(|f| {
        f.file == "app.ts"
            && f.message
                .contains("stored routine body could not be resolved")
    }));
    assert!(routine_findings
        .iter()
        .any(|f| f.file == "app.ts" && f.target.as_deref() == Some("for-share")));

    let gap_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-inventory/fixture/gap-multiplicity");
    let gap_findings = check_with_files(&gap_root, &config, &[gap_root.join("app.ts")]).unwrap();
    assert!(gap_findings.iter().any(|f| {
        f.file == "app.ts" && f.message.contains("SQL could not be parsed completely")
    }));
}

#[test]
fn rule_def_round_trip_preserves_explicit_error_severity_for_lock_reason() {
    crate::tests::install_for_test();
    let rule: RuleDef = serde_yaml::from_str(&format!(
        "rule: {RULE_ID}\nscope: repository\nseverity: error\n"
    ))
    .unwrap();
    assert_eq!(rule.severity, RuleSeverity::Error);
    let serialized = serde_yaml::to_string(&rule).unwrap();
    let round_tripped: RuleDef = serde_yaml::from_str(&serialized).unwrap();
    assert_eq!(round_tripped.severity, RuleSeverity::Error);
}

#[test]
fn exported_fragment_reason_outside_rule_paths_reuses_one_parse() {
    crate::tests::install_for_test();
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&fixture(
        "exported-fragment-scope",
    ));
    no_mistakes_core::ast::begin_parse_count(&root);
    let report = no_mistakes_core::test_support::check_json(serde_json::json!({
        "root": root,
        "config": ".no-mistakes.yml",
    }))
    .unwrap();
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    assert!(!report.is_empty());
    for path in ["src/run.mts", "sql/fragments.mts"] {
        assert_eq!(counts.get(&root.join(path)), Some(&1), "{counts:#?}");
    }
}

#[test]
fn unmatched_advisory_in_do_reports_unanalyzable_for_native_and_embedded() {
    crate::tests::install_for_test();
    let root = fixture("unmatched-advisory");
    let config = rule_config(serde_json::json!({
        "importSpecifier": "@example/db",
        "executorNames": ["query"],
        "sqlInclude": ["sql/**/*.sql"],
        "unanalyzable": "report",
    }));
    let files = vec![root.join("sql/advisory.sql"), root.join("src/app.ts")];
    let findings = check_with_files(&root, &config, &files).unwrap();
    assert!(
        findings.iter().any(|f| {
            f.file == "sql/advisory.sql"
                && f.message
                    .contains("advisory lock call could not be matched to its SQL source")
        }),
        "{findings:#?}"
    );
    assert!(
        findings.iter().any(|f| {
            f.file == "src/app.ts"
                && f.message
                    .contains("advisory lock call could not be matched to its SQL source")
        }),
        "{findings:#?}"
    );
    let with_helper = rule_config(serde_json::json!({
        "importSpecifier": "@example/db",
        "executorNames": ["query"],
        "helpers": ["pg_catalog.pg_advisory_xact_lock"],
        "sqlInclude": ["sql/**/*.sql"],
        "unanalyzable": "report",
    }));
    let helper_findings = check_with_files(&root, &with_helper, &files).unwrap();
    assert!(
        helper_findings.iter().all(|f| !f
            .message
            .contains("advisory lock call could not be matched to its SQL source")),
        "{helper_findings:#?}"
    );
    assert!(
        helper_findings
            .iter()
            .any(|f| f.file == "sql/advisory.sql" && f.target.as_deref() == Some("helper")),
        "{helper_findings:#?}"
    );
    assert!(
        helper_findings
            .iter()
            .any(|f| f.file == "src/app.ts" && f.target.as_deref() == Some("helper")),
        "{helper_findings:#?}"
    );
}
