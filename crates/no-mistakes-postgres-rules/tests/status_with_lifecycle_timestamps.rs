use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::status_with_lifecycle_timestamps::{
    compile_options, evaluate, Compiled, Options, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct RuleDoc {
    rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
struct RuleEntry {
    message: Option<String>,
    options: serde_yaml::Value,
}

fn shared_catalog() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/status-lifecycle")
}

fn fixture_dir(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-status-with-lifecycle-timestamps/fixture")
        .join(scenario)
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-status-with-lifecycle-timestamps/configs")
        .join(format!("{name}.yml"))
}

fn compile_from_file(path: &Path) -> Compiled {
    let raw = std::fs::read_to_string(path).unwrap();
    let doc: RuleDoc = serde_yaml::from_str(&raw).unwrap();
    let rule = &doc.rules[0];
    let mut options: Options = serde_yaml::from_value(rule.options.clone()).unwrap();
    if options.schema_catalog_path.is_empty() {
        options.schema_catalog_path = "schema.json".into();
    }
    compile_options(&options, rule.message.clone()).unwrap()
}

fn run_with_config(root: &Path, config: &Path) -> Vec<RuleFinding> {
    let compiled = compile_from_file(config);
    let json = std::fs::read_to_string(root.join(&compiled.schema_catalog_path)).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&compiled, &catalog)
}

#[test]
fn main_catalog_reports_stored_status_beside_lifecycle_timestamps_in_deterministic_order() {
    let findings = run_with_config(&shared_catalog(), &config_path("main"));
    let targets: Vec<&str> = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.rule, RULE_ID);
            finding.target.as_deref().unwrap()
        })
        .collect();
    assert_eq!(
        targets,
        [
            "table:both_names",
            "table:deliveries",
            "table:generated_state",
            "table:payments",
            "table:precise_events",
        ]
    );
    assert!(findings[0].message.contains(
        "table stores status column state next to lifecycle timestamps started_at, finished_at"
    ));
    assert!(findings[1].message.contains(
        "table stores status column state next to lifecycle timestamps sent_at, failed_at"
    ));
    assert!(findings[2].message.contains(
        "table stores status column state next to lifecycle timestamps sent_at, bounced_at"
    ));
    assert!(findings[3].message.contains(
        "table stores status column status next to lifecycle timestamps payment_failed_at, paid_at"
    ));
    assert!(findings[4].message.contains(
        "table stores status column status next to lifecycle timestamps sent_at, failed_at"
    ));
}

#[test]
fn option_toggles_allowlists_and_custom_messages_behave_as_configured() {
    let root = shared_catalog();
    assert!(run_with_config(&root, &config_path("no-verbs")).is_empty());
    assert!(run_with_config(&root, &config_path("empty-verbs")).is_empty());

    let cols_and_verbs: Vec<_> = run_with_config(&root, &config_path("columns-and-verbs"))
        .into_iter()
        .filter_map(|finding| finding.target)
        .collect();
    assert!(cols_and_verbs
        .iter()
        .any(|target| target == "table:deliveries"));
    assert!(cols_and_verbs
        .iter()
        .any(|target| target == "table:payments"));
    assert!(cols_and_verbs
        .iter()
        .all(|target| target != "table:invoice_drafts"));

    let status_only: Vec<_> = run_with_config(&root, &config_path("status-only"))
        .into_iter()
        .filter_map(|finding| finding.target)
        .collect();
    assert!(status_only.iter().any(|target| target == "table:payments"));
    assert!(status_only
        .iter()
        .all(|target| target != "table:deliveries"));

    let min_one = run_with_config(&root, &config_path("min-one"));
    assert!(min_one.iter().any(|finding| finding.target.as_deref()
        == Some("table:invoice_drafts")
        && finding
            .message
            .contains("next to lifecycle timestamps sent_at")));

    let min_three = run_with_config(&root, &config_path("min-three"));
    assert!(min_three
        .iter()
        .all(|finding| finding.target.as_deref() != Some("table:deliveries")));

    let allowed = run_with_config(&root, &config_path("allow-deliveries"));
    assert!(allowed
        .iter()
        .all(|finding| finding.target.as_deref() != Some("table:deliveries")));
    assert!(allowed
        .iter()
        .any(|finding| finding.target.as_deref() == Some("table:payments")));

    let stale = run_with_config(&root, &config_path("stale-missing"));
    assert!(stale.iter().any(|finding| finding
        .message
        .contains("stale postgres-status-with-lifecycle-timestamps allow entry: table:missing")));

    let custom = run_with_config(&root, &config_path("custom-message"));
    assert!(custom.iter().any(|finding| finding
        .message
        .contains("use one source of truth: schema.json: table:deliveries: table stores")));
}

#[test]
fn saved_pass_fail_and_stale_allow_fixtures_match_expected_outcomes() {
    let pass_dir = fixture_dir("pass");
    assert!(run_with_config(&pass_dir, &pass_dir.join(".no-mistakes.yml")).is_empty());

    let fail_dir = fixture_dir("fail");
    let fail = run_with_config(&fail_dir, &fail_dir.join(".no-mistakes.yml"));
    assert!(fail.iter().any(|finding| finding.message.contains(
        "table stores status column state next to lifecycle timestamps sent_at, failed_at"
    )));

    let stale_dir = fixture_dir("fail-stale-allow");
    let stale = run_with_config(&stale_dir, &stale_dir.join(".no-mistakes.yml"));
    assert!(stale.iter().any(|finding| finding
        .message
        .contains("stale postgres-status-with-lifecycle-timestamps allow entry: table:missing")));
}
