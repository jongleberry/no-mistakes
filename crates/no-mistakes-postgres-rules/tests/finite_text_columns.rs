use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::finite_text_columns::{compile, evaluate, Evaluation, Options};
use std::path::PathBuf;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn load_rule(config_rel: &str) -> (Options, Option<String>) {
    let yaml = std::fs::read_to_string(repo_root().join(config_rel)).unwrap();
    let config: serde_yaml::Value = serde_yaml::from_str(&yaml).unwrap();
    let rule = &config["rules"][0];
    let mut options = rule["options"].clone();
    if !config["postgresCatalog"].is_null() {
        options["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(options).unwrap();
    let message = rule["message"].as_str().map(str::to_string);
    (options, message)
}

fn evaluate_saved(schema_rel: &str, config_rel: &str) -> Evaluation {
    let (options, message) = load_rule(config_rel);
    let compiled = compile(&options, message).unwrap();
    let json = std::fs::read_to_string(repo_root().join(schema_rel)).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&catalog, &compiled, options.schema_catalog_path())
}

#[test]
fn review_followups_and_custom_message_preserve_findings() {
    let eval = evaluate_saved(
        "fixtures/postgres/finite-text/review-followups/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/review.yml",
    );
    let targets: Vec<_> = eval
        .findings
        .iter()
        .filter_map(|finding| finding.target.as_deref())
        .collect();
    assert_eq!(
        targets,
        [
            "column:accounts.bounded_state",
            "column:accounts.peer_status",
            "column:accounts.quoted_kind",
            "column:accounts.status",
        ]
    );
    assert!(eval
        .findings
        .iter()
        .all(|finding| !finding.message.contains("foreign_status")
            && !finding.message.contains("generated_status")
            && !finding.message.contains("malformed_state")));
    let custom = evaluate_saved(
        "fixtures/postgres/finite-text/review-followups/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/custom-message.yml",
    );
    assert_eq!(custom.findings.len(), 5);
    assert!(custom.findings.iter().all(|finding| finding
        .message
        .starts_with("replace this with a lookup table: schema.json: column:")));
}

#[test]
fn peer_and_long_value_formatting_match_saved_scenarios() {
    let pair = evaluate_saved(
        "fixtures/postgres/finite-text/unit/scenarios/peer-pair/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/catalog.yml",
    );
    assert!(pair.findings[0]
        .message
        .contains("invoices.status has the same values"));

    let multi = evaluate_saved(
        "fixtures/postgres/finite-text/unit/scenarios/peer-multiple/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/catalog.yml",
    );
    assert!(multi.findings[0]
        .message
        .contains("b.status, c.status and d.status have the same values"));

    let long_values = evaluate_saved(
        "fixtures/postgres/finite-text/unit/scenarios/long-values/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/catalog.yml",
    );
    assert!(long_values.findings[0].message.contains("… (2 more)"));

    let long_peers = evaluate_saved(
        "fixtures/postgres/finite-text/unit/scenarios/long-peers/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/catalog.yml",
    );
    assert!(long_peers.findings[0].message.contains("and 1 more"));
}

#[test]
fn ignore_table_patterns_allow_stale_and_fixtures_report_expected_outcomes() {
    let ignored = evaluate_saved(
        "fixtures/postgres/finite-text/unit/scenarios/archive-ignored/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/ignore-archive.yml",
    );
    assert!(ignored.findings.is_empty());
    assert_eq!(ignored.used_ignore_table_patterns, [true]);

    let stale = evaluate_saved(
        "fixtures/postgres/finite-text/unit/scenarios/allow-stale/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/allow-stale.yml",
    );
    assert_eq!(stale.findings.len(), 1);
    assert!(stale.findings[0]
        .message
        .contains("stale postgres-finite-text-columns allow entry: column:payments.missing"));

    let pass = evaluate_saved(
        "fixtures/postgres/finite-text/pass/schema.json",
        "test-cases/rules/postgres-finite-text-columns/configs/catalog.yml",
    );
    assert!(pass.findings.is_empty());

    let fixture_pass = evaluate_saved(
        "test-cases/rules/postgres-finite-text-columns/fixture/pass/schema.json",
        "test-cases/rules/postgres-finite-text-columns/fixture/pass/.no-mistakes.yml",
    );
    assert!(fixture_pass.findings.is_empty());

    let fixture_fail = evaluate_saved(
        "test-cases/rules/postgres-finite-text-columns/fixture/fail/schema.json",
        "test-cases/rules/postgres-finite-text-columns/fixture/fail/.no-mistakes.yml",
    );
    assert_eq!(fixture_fail.findings.len(), 1);
    assert_eq!(
        fixture_fail.findings[0].target.as_deref(),
        Some("column:invoices.status")
    );

    let fixture_stale = evaluate_saved(
        "test-cases/rules/postgres-finite-text-columns/fixture/fail-stale-allow/schema.json",
        "test-cases/rules/postgres-finite-text-columns/fixture/fail-stale-allow/.no-mistakes.yml",
    );
    assert_eq!(fixture_stale.findings.len(), 1);
    assert!(fixture_stale.findings[0]
        .message
        .contains("stale postgres-finite-text-columns allow entry: column:accounts.missing"));
}
