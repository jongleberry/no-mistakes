use super::*;
use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::schema::RuleSeverity;

mod edge_cases;

pub(super) fn fixture(scenario: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-lock-reason/fixture")
        .join(scenario)
}

#[test]
fn default_severity_is_advisory_and_can_be_raised_to_error() {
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
    let root = fixture("co-demand");
    let session = AnalysisSession::new(None);
    let both = session
        .config(&root, Some(Path::new(".no-mistakes.yml")))
        .unwrap();
    let only = session
        .config(&root, Some(Path::new("inventory-only.yml")))
        .unwrap();
    let mut plan_both = crate::codebase::check_facts::CheckFactPlan::default();
    crate::codebase::postgres::configure_prepared_postgres_plan(&root, &both, &mut plan_both)
        .unwrap();
    crate::codebase::postgres::assign_prepared_embedded_sql_options(&both, &mut plan_both).unwrap();
    let mut plan_only = crate::codebase::check_facts::CheckFactPlan::default();
    crate::codebase::postgres::configure_prepared_postgres_plan(&root, &only, &mut plan_only)
        .unwrap();
    crate::codebase::postgres::assign_prepared_embedded_sql_options(&only, &mut plan_only).unwrap();
    assert_eq!(plan_both.embedded_sql_options.len(), 1);
    assert_eq!(
        plan_both.embedded_sql_options,
        plan_only.embedded_sql_options
    );
    assert!(plan_both.postgres_lock_inventory);
}

#[test]
fn check_with_files_honors_suppression_and_custom_message_prefix() {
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
        .all(|finding| finding.message.starts_with("[lock-policy] ")));
}

#[test]
fn co_demand_does_not_repeat_prepared_sql_projections() {
    let root = fixture("co-demand");
    let count_projections = |config_file: &str| {
        let observer = crate::diagnostics::InvocationObserver::new(true);
        let report = crate::diagnostics::with_observer(Some(Arc::clone(&observer)), || {
            crate::test_support::check_json(serde_json::json!({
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/postgres-lock-inventory-core/variants");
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
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/postgres-lock-inventory-core/imported");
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
