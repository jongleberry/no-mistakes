use super::{assert_saved_fixture_with_env_and_args, fixture_root, run_cli};
use serde_json::{json, Value};
use std::path::PathBuf;

#[test]
fn check_selectors_split_applications_of_the_same_rule() {
    let root = fixture_root("mixed-applications");
    let selector = "requires:schemaCatalogPath";
    let static_run = run_cli(&root, &["--format", "json", "--skip", selector]);
    assert_eq!(static_run.status.code(), Some(1), "{static_run:?}");
    let report: Value = serde_json::from_slice(&static_run.stdout).unwrap();
    assert!(report.get("incomplete").is_none(), "{report}");
    assert_eq!(report["rules"][0]["file"], "static/001.sql", "{report}");
    assert_eq!(
        report["skippedRules"],
        json!([{
            "rule": "postgres-redundant-index",
            "reason": "matched-skip",
            "selector": selector,
            "applicationIndex": 2,
        }])
    );

    let catalog_run = run_cli(&root, &["--format", "json", "--only", selector]);
    assert_eq!(catalog_run.status.code(), Some(1), "{catalog_run:?}");
    let report: Value = serde_json::from_slice(&catalog_run.stdout).unwrap();
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["rule"], "unused-disable-directive");
    assert_eq!(findings[0]["file"], "catalog/001.sql");
    assert_eq!(
        report["incomplete"][0]["consumer"],
        "postgres-redundant-index"
    );
    assert_eq!(
        report["skippedRules"],
        json!([{
            "rule": "postgres-redundant-index",
            "reason": "excluded-by-only",
            "selector": selector,
            "applicationIndex": 1,
        }])
    );
    assert_saved_fixture_with_env_and_args(
        "check_selectors_skip_catalog_application",
        &[("mixed_applications", root.clone(), PathBuf::new())],
        &[],
        &["--skip", selector],
    );
    let human = run_cli(&root, &["--skip", selector]);
    assert!(String::from_utf8_lossy(&human.stdout).contains("postgres-redundant-index#2"));
}

#[test]
fn check_selectors_report_effort_fallback_after_skipping_a_partner() {
    let root = fixture_root("timeout-partner");
    let full = run_cli(&root, &["--format", "json"]);
    assert_eq!(full.status.code(), Some(0), "{full:?}");
    let report: Value = serde_json::from_slice(&full.stdout).unwrap();
    assert_eq!(
        report["advisories"][0]["rule"],
        "github-actions-step-timeouts"
    );
    assert!(report.get("analysisFallbacks").is_none(), "{report}");

    let selected = run_cli(
        &root,
        &["--format", "json", "--skip", "github-actions-step-timeouts"],
    );
    assert_eq!(selected.status.code(), Some(1), "{selected:?}");
    let report: Value = serde_json::from_slice(&selected.stdout).unwrap();
    assert_eq!(report["rules"][0]["rule"], "github-actions-job-timeouts");
    assert_eq!(
        report["analysisFallbacks"][0]["effective"], "max",
        "{report}"
    );
}
