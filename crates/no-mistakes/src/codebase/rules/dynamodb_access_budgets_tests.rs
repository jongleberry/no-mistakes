use super::{check_with_files, diagnostics_prepared, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::config::v2::NoMistakesConfig;
use crate::dynamodb_api::{budgets, DynamodbBudgetsApiOptions};
use no_mistakes_dynamodb_engine::budgets::model::DynamoScenarioBudget;
use std::path::PathBuf;

fn fixture_dir(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/fixture")
        .join(name)
}

fn parse_config(yaml: &str) -> NoMistakesConfig {
    serde_yaml::from_str(yaml).expect("parse budget rule config")
}

#[test]
fn check_with_files_supports_include_scoping_and_custom_message_prefix() {
    let root = fixture_dir("cost-amplification");
    let config = parse_config(
        r#"
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    message: "Custom budget notice"
    options:
      include:
        - "metrics/*.json"
      defaultBudget:
        maxRequests: 5
        maxEvaluatedItems: 500
"#,
    );
    let files = vec![root.join("metrics/cost.json")];
    let findings = check_with_files(&root, &config, &files).expect("evaluate include files");
    assert!(!findings.is_empty());
    assert!(findings
        .iter()
        .all(|f| f.rule == RULE_ID && f.message.starts_with("Custom budget notice: ")));
}

#[test]
fn diagnostics_prepared_handles_missing_metrics_and_sanitization_errors() {
    let root = fixture_dir("cost-amplification");
    let missing_cfg = parse_config(
        r#"
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    options:
      metricsPaths:
        - metrics/missing.json
      defaultBudget:
        maxRequests: 5
"#,
    );
    let session = AnalysisSession::new(None);
    let _ = session.visible_paths(&root);
    let sources = session
        .existing_sources_for(&root)
        .expect("root sources discovered");
    let Err(err) = diagnostics_prepared(&root, &missing_cfg, &[], &sources, None, false) else {
        panic!("missing metrics without session should fail");
    };
    assert!(
        err.to_string().contains("Could not read DynamoDB metrics input"),
        "{err:#}"
    );

    let ok = diagnostics_prepared(&root, &missing_cfg, &[], &sources, Some(&session), false)
        .expect("missing metrics with session records failure");
    assert!(ok.findings.is_empty());
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].consumer, RULE_ID);

    let raw_root = fixture_dir("sanitization-reject");
    let raw_cfg = parse_config(
        r#"
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    options:
      metricsPaths:
        - metrics/raw.json
      defaultBudget:
        maxRequests: 5
"#,
    );
    let _ = session.visible_paths(&raw_root);
    let raw_sources = session
        .existing_sources_for(&raw_root)
        .expect("raw root sources discovered");
    let raw_diag = diagnostics_prepared(&raw_root, &raw_cfg, &[], &raw_sources, None, false)
        .expect("sanitization failure recorded as unanalyzable");
    assert!(
        raw_diag
            .findings
            .iter()
            .chain(raw_diag.advisories.iter())
            .any(|f| f.target.as_deref() == Some("sanitization-or-parse")),
        "findings={:?} advisories={:?}",
        raw_diag.findings,
        raw_diag.advisories
    );
}

#[test]
fn dynamodb_api_budgets_validates_inputs_and_applies_budget_overrides() {
    let root = fixture_dir("cost-amplification");
    let err = budgets(&DynamodbBudgetsApiOptions {
        root: Some(root.clone()),
        ..Default::default()
    })
    .expect_err("empty metrics should error");
    assert!(err.to_string().contains("metricsPaths"));

    let report = budgets(&DynamodbBudgetsApiOptions {
        root: Some(root),
        metrics_paths: vec![PathBuf::from("metrics/cost.json")],
        budgets: vec![DynamoScenarioBudget {
            scenario: Some("history-sortkey-range".to_owned()),
            max_requests: Some(5),
            ..Default::default()
        }],
        default_budget: Some(DynamoScenarioBudget {
            max_requests: Some(5),
            max_evaluated_items: Some(500),
            ..Default::default()
        }),
        ..Default::default()
    })
    .expect("budget overrides succeed");
    assert_eq!(report.scenarios.len(), 4);
    assert!(!report.violations.is_empty());
}

#[test]
fn explicit_metrics_honor_exclusions_unanalyzable_visible_rows_and_inline_budget_config() {
    let root = fixture_dir("cost-amplification");
    let excluded_cfg = parse_config(
        r#"
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    exclude:
      - "metrics/cost.json"
    options:
      metricsPaths:
        - metrics/cost.json
      defaultBudget:
        maxRequests: 5
"#,
    );
    let findings = check_with_files(&root, &excluded_cfg, &[]).expect("excluded metrics skipped");
    assert!(findings.is_empty(), "{findings:?}");

    let configs_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-budgets/configs");
    let inline_report = budgets(&DynamodbBudgetsApiOptions {
        root: Some(configs_root.clone()),
        budget_config: Some(PathBuf::from("inline-budget.yml")),
        ..Default::default()
    })
    .expect("budgetConfig inline metrics preserved");
    assert_eq!(inline_report.scenarios.len(), 1);
    assert!(inline_report
        .violations
        .iter()
        .any(|v| v.scenario == "inline-config-scenario" && v.target == "budget-requests"));

    let advise_cfg = parse_config(
        r#"
unanalyzable: advise
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    options:
      metricsPaths:
        - missing-visible.json
      defaultBudget:
        maxScanToVisibleRatio: 5.0
"#,
    );
    let session = AnalysisSession::new(None);
    let _ = session.visible_paths(&configs_root);
    let sources = session
        .existing_sources_for(&configs_root)
        .expect("configs root sources");
    let diag = diagnostics_prepared(&configs_root, &advise_cfg, &[], &sources, None, false)
        .expect("unknown visibleRows routed through unanalyzable");
    assert!(diag.findings.is_empty(), "{:?}", diag.findings);
    assert!(diag
        .advisories
        .iter()
        .any(|f| f.target.as_deref() == Some("unknown-visible-rows")));
}

#[test]
fn explicit_metrics_ignore_discovery_include_and_empty_selection_skips_required_faults() {
    let root = fixture_dir("cost-amplification");
    let excluded_fault_cfg = parse_config(
        r#"
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    exclude:
      - "metrics/cost.json"
    options:
      metricsPaths:
        - metrics/cost.json
      defaultBudget:
        requiredFaults: [throttling]
"#,
    );
    let excluded_findings =
        check_with_files(&root, &excluded_fault_cfg, &[]).expect("excluded skips fault check");
    assert!(excluded_findings.is_empty(), "{excluded_findings:?}");

    let raw_root = fixture_dir("sanitization-reject");
    let raw_advise_fault_cfg = parse_config(
        r#"
unanalyzable: advise
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    options:
      metricsPaths:
        - metrics/raw.json
      defaultBudget:
        requiredFaults: [throttling]
"#,
    );
    let session = AnalysisSession::new(None);
    let _ = session.visible_paths(&raw_root);
    let raw_sources = session
        .existing_sources_for(&raw_root)
        .expect("raw root sources");
    let raw_diag = diagnostics_prepared(&raw_root, &raw_advise_fault_cfg, &[], &raw_sources, None, false)
        .expect("malformed under advise skips empty fault check");
    assert!(raw_diag.findings.is_empty(), "{:?}", raw_diag.findings);
    assert!(raw_diag
        .advisories
        .iter()
        .any(|f| f.target.as_deref() == Some("sanitization-or-parse")));

    let both_include_and_explicit_cfg = parse_config(
        r#"
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    options:
      include: ["other/**/*.json"]
      metricsPaths:
        - metrics/cost.json
      defaultBudget:
        maxRequests: 5
"#,
    );
    let explicit_findings = check_with_files(&root, &both_include_and_explicit_cfg, &[])
        .expect("explicit metricsPaths bypass discovery include");
    assert!(
        explicit_findings
            .iter()
            .any(|f| f.target.as_deref() == Some("budget-requests")),
        "{explicit_findings:?}"
    );

    let unmatched_discovery_cfg = parse_config(
        r#"
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    options:
      include: ["metrics/fault-*.json"]
      defaultBudget:
        requiredFaults: [throttling]
"#,
    );
    let discovery_findings =
        check_with_files(&root, &unmatched_discovery_cfg, &[root.join("metrics/cost.json")])
            .expect("unmatched discovery emits missing fault");
    assert!(
        discovery_findings
            .iter()
            .any(|f| f.target.as_deref() == Some("missing-fault-scenario")),
        "{discovery_findings:?}"
    );

    let out_of_scope_cfg = parse_config(
        r#"
rules:
  - rule: dynamodb-access-budgets
    scope: repository
    include: ["apps/orders/**"]
    options:
      include: ["**/cost.json"]
      defaultBudget:
        requiredFaults: [throttling]
"#,
    );
    let out_of_scope_findings =
        check_with_files(&root, &out_of_scope_cfg, &[root.join("metrics/cost.json")])
            .expect("out-of-scope metrics do not satisfy discovery");
    assert!(
        out_of_scope_findings
            .iter()
            .any(|f| f.target.as_deref() == Some("missing-fault-scenario")),
        "{out_of_scope_findings:?}"
    );
}
