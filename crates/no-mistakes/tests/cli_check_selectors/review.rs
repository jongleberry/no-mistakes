use super::{assert_saved_fixture_with_env_and_args, fixture_root, run_cli};
use serde_json::{json, Value};
use std::{path::PathBuf, process::Output};

#[test]
fn check_json_snapshot_selector_keeps_invalid_placement_in_retained_scope() {
    assert_saved_fixture_with_env_and_args(
        "check_selectors_invalid_placement",
        &[(
            "doc_placement",
            fixture_root("doc-placement"),
            PathBuf::new(),
        )],
        &[],
        &["--skip", "requires:schemaCatalogPath"],
    );
}

fn assert_one_directive_index_build(output: &Output) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr
            .lines()
            .any(|line| line == "[work] check.directive-selector-index-builds: 1"),
        "{stderr}"
    );
}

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
    assert!(findings.is_empty(), "{report}");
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
    let human = run_cli(&root, &["--skip", selector, "--verbose-timings"]);
    assert_one_directive_index_build(&human);
    assert!(String::from_utf8_lossy(&human.stdout).contains("postgres-redundant-index#2"));
}

#[test]
fn check_selectors_report_effort_fallback_after_skipping_a_partner() {
    let root = fixture_root("timeout-partner");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_timeout_partner_full",
        &[("timeout_partner", root.clone(), PathBuf::new())],
        &[],
        &[],
    );
    assert_saved_fixture_with_env_and_args(
        "check_selectors_timeout_partner_skipped",
        &[("timeout_partner", root, PathBuf::new())],
        &[],
        &["--skip", "github-actions-step-timeouts"],
    );
}

#[test]
fn check_selectors_preserve_unknown_directives_and_exempt_omitted_domains() {
    let unknown = fixture_root("unknown-directive");
    let output = run_cli(
        &unknown,
        &[
            "--format",
            "json",
            "--verbose-timings",
            "--skip",
            "no-empty-or-comments-only-files",
        ],
    );
    assert_one_directive_index_build(&output);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(
        report["advisories"].as_array().unwrap().len(),
        1,
        "{report}"
    );
    assert_eq!(report["advisories"][0]["rule"], "invalid-disable-directive");
    assert_eq!(
        report["advisories"][0]["target"],
        "no-empty-or-comment-only-files"
    );
    assert_saved_fixture_with_env_and_args(
        "check_selectors_unknown_directive",
        &[("unknown_directive", unknown, PathBuf::new())],
        &[],
        &["--skip", "no-empty-or-comments-only-files"],
    );

    for fixture in ["queue-directive", "integration-directive"] {
        let root = fixture_root(fixture);
        for args in [
            vec!["--format", "json"],
            vec![
                "--format",
                "json",
                "--only",
                "no-empty-or-comments-only-files",
            ],
        ] {
            let output = run_cli(&root, &args);
            assert_eq!(output.status.code(), Some(0), "{output:?}");
            let report: Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(report["rules"], json!([]), "{report}");
            assert_eq!(report["queues"], json!([]), "{report}");
            assert_eq!(report["integration"], json!([]), "{report}");
        }
    }
    let coverage = fixture_root("unknown-directive");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_unknown_directive_without_git_base",
        &[(
            "unknown_directive",
            coverage.clone(),
            coverage.join("coverage.yml"),
        )],
        &[],
        &["--skip", "coverage-patch"],
    );
}

#[test]
fn check_selectors_keep_trigger_only_and_optional_catalog_applications_static() {
    let selector = "requires:schemaCatalogPath";
    let trigger_root = fixture_root("trigger-only");
    let trigger = run_cli(&trigger_root, &["--format", "json", "--skip", selector]);
    assert_eq!(trigger.status.code(), Some(1), "{trigger:?}");
    let report: Value = serde_json::from_slice(&trigger.stdout).unwrap();
    assert_eq!(
        report["rules"][0]["rule"], "postgres-lock-written-rows-only",
        "{report}"
    );
    assert!(report.get("skippedRules").is_none(), "{report}");
    assert!(report.get("incomplete").is_none(), "{report}");

    assert_saved_fixture_with_env_and_args(
        "check_selectors_trigger_only",
        &[("trigger_only", trigger_root, PathBuf::new())],
        &[],
        &["--skip", selector],
    );

    let sql_only = fixture_root("trigger-only");
    for config in ["sql-only.yml", "rule-sql-only.yml", "options-sql-only.yml"] {
        let output = run_cli(
            &sql_only,
            &["--config", config, "--format", "json", "--skip", selector],
        );
        assert_eq!(output.status.code(), Some(1), "{config}: {output:?}");
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(
            report["rules"][0]["target"], "row-lock-in-trigger-function",
            "{config}: {report}"
        );
        assert!(report.get("skippedRules").is_none(), "{config}: {report}");
    }

    let optional_root = fixture_root("optional-catalog");
    let optional = run_cli(&optional_root, &["--format", "json", "--skip", selector]);
    assert_eq!(optional.status.code(), Some(0), "{optional:?}");
    let report: Value = serde_json::from_slice(&optional.stdout).unwrap();
    assert_eq!(
        report["skippedRules"],
        json!([{
            "rule": "postgres-column-check-constraints",
            "reason": "matched-skip",
            "selector": selector,
            "applicationIndex": 2,
        }])
    );
}

#[test]
fn check_selectors_excluded_application_never_judges_its_directives() {
    let selector = "requires:schemaCatalogPath";
    let root = fixture_root("excluded-application");
    let fixture = [("excluded_application", root.clone(), PathBuf::new())];
    assert_saved_fixture_with_env_and_args(
        "check_selectors_excluded_application_only",
        &fixture,
        &[],
        &["--only", selector],
    );
    assert_saved_fixture_with_env_and_args(
        "check_selectors_excluded_application_skip",
        &fixture,
        &[],
        &["--skip", selector],
    );
    assert_saved_fixture_with_env_and_args(
        "check_selectors_excluded_application_control",
        &fixture,
        &[],
        &[],
    );
}
