use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::{Command, Output};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/sql-policy-effort")
}

fn check(config: &str, effort: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command
        .args(["check", "--root"])
        .arg(root())
        .args(["--config", config, "--format", "json"]);
    if let Some(effort) = effort {
        command.args(["--effort", effort]);
    }
    command.output().unwrap()
}

fn report(config: &str, effort: Option<&str>) -> Value {
    let output = check(config, effort);
    assert_eq!(
        output.status.code(),
        Some(1),
        "{config}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn assert_semantics(report: &Value, policy: &str) {
    assert_eq!(report["warnings"], json!([]), "{report}");
    let definite: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding.get("queryCause").is_none())
        .map(|finding| {
            json!({
                "rule": finding["rule"], "file": finding["file"],
                "line": finding["line"], "target": finding["target"]
            })
        })
        .collect();
    let expected: Vec<_> = ["postgres-explicit-columns", "postgres-required-predicates"]
        .into_iter()
        .flat_map(|rule| {
            [9, 10, 19].map(|line| {
                json!({"rule": rule, "file": "src/queries.ts", "line": line, "target": "accounts"})
            })
        })
        .collect();
    // Exact witnesses protect direct/const/helper recovery and both suppressions.
    // Good bind templates must not become residual uncertainty at low effort.
    assert_eq!(definite, expected, "{report}");
    let uncertain: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding.get("queryCause").is_some())
        .collect();
    let advice: Vec<_> = report["advisories"].as_array().unwrap().iter().collect();
    for (rows, enabled) in [
        (uncertain, policy == "report"),
        (advice, policy == "advise"),
    ] {
        assert_eq!(rows.len(), if enabled { 2 } else { 0 }, "{report}");
        for (row, (line, cause)) in rows
            .iter()
            .zip([(25, "opaque-sql-tail"), (26, "invalid-sql")])
        {
            assert_eq!(row["file"], "src/queries.ts");
            assert_eq!(row["line"], line);
            assert_eq!(row["queryCause"], cause);
            assert_eq!(
                row["affectedRules"],
                json!(["postgres-explicit-columns", "postgres-required-predicates"])
            );
        }
    }
}

fn assert_low_rewrite(report: &Value, rule: Option<&str>) {
    let rows: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .chain(report["advisories"].as_array().unwrap())
        // The dynamic SQL shape needs a rewrite; malformed SQL needs a syntax fix.
        .filter(|row| {
            row["line"] == 25
                && rule.is_none_or(|rule| {
                    row["affectedRules"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r == rule)
                })
        })
        .collect();
    assert!(!rows.is_empty(), "{report}");
    for row in rows {
        let message = row["message"].as_str().unwrap();
        for text in ["effort low", "literal string", "one local const"] {
            assert!(message.contains(text), "{row}");
        }
    }
}

#[test]
fn low_report_preserves_literal_and_helper_violations_and_reports_unknown_sql() {
    let report = report("low-report.yml", None);
    assert_semantics(&report, "report");
    assert_low_rewrite(&report, None);
}

#[test]
fn low_advise_moves_only_unknown_and_malformed_sql_to_advisories() {
    let report = report("low-advise.yml", None);
    assert_semantics(&report, "advise");
    assert_low_rewrite(&report, None);
}

#[test]
fn low_ignore_keeps_all_proven_column_and_predicate_violations() {
    assert_semantics(&report("low-ignore.yml", None), "ignore");
}

#[test]
fn default_and_explicit_max_keep_identical_json_and_exit_status() {
    let default = check("default.yml", None);
    let explicit = check("max.yml", None);
    let invocation = check("default.yml", Some("max"));
    assert_eq!(default.status.code(), Some(1));
    assert_eq!(explicit.status.code(), default.status.code());
    assert_eq!(invocation.status.code(), default.status.code());
    assert_eq!(default.stdout, explicit.stdout);
    assert_eq!(default.stdout, invocation.stdout);
    assert_eq!(default.stderr, explicit.stderr);
    assert_eq!(default.stderr, invocation.stderr);
    let report = serde_json::from_slice(&default.stdout).unwrap();
    assert_semantics(&report, "report");
}

#[test]
fn raw_sql_keeps_identical_findings_and_syntax_diagnostics_at_both_efforts() {
    let low = check("raw.yml", Some("low"));
    let max = check("raw.yml", Some("max"));
    assert_eq!(low.status.code(), Some(1));
    assert_eq!(max.status.code(), low.status.code());
    assert_eq!(low.stdout, max.stdout);
    assert_eq!(low.stderr, max.stderr);
    let value: Value = serde_json::from_slice(&low.stdout).unwrap();
    let rows = value["rules"].as_array().unwrap();
    assert_eq!(rows.len(), 4, "{value}");
    for rule in ["postgres-explicit-columns", "postgres-required-predicates"] {
        let actual: Vec<_> = rows
            .iter()
            .filter(|row| row["rule"] == rule)
            .map(|row| {
                (
                    row["file"].as_str().unwrap(),
                    row["line"].as_u64().unwrap(),
                    row["target"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(
            actual,
            [("raw.sql", 1, "accounts"), ("raw.sql", 2, "unanalyzable")]
        );
    }
}

#[test]
fn mixed_applications_use_their_own_effort_and_ordinary_sql_scope() {
    let mixed = report("mixed.yml", None);
    assert_semantics(&mixed, "advise");
    assert_low_rewrite(&mixed, Some("postgres-explicit-columns"));
    let verdicts = |config: &str, effort: Option<&str>| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command.arg("check").arg("--root").arg(root()).args([
            "--config",
            config,
            "--format",
            "json",
            "--include-sql-verdicts",
            "--lock-timeout",
            "0",
        ]);
        if let Some(effort) = effort {
            command.args(["--effort", effort]);
        }
        let result = command.output().unwrap();
        assert_eq!(result.status.code(), Some(1));
        serde_json::from_slice::<Value>(&result.stdout).unwrap()["sqlVerdicts"].clone()
    };
    let mixed = verdicts("mixed.yml", None);
    for (rule, effort) in [
        ("postgres-explicit-columns", "low"),
        ("postgres-required-predicates", "max"),
    ] {
        let for_rule = |rows: &Value| {
            rows.as_array()
                .unwrap()
                .iter()
                .filter(|r| r["rule"] == rule)
                .cloned()
                .collect::<Vec<_>>()
        };
        let actual = for_rule(&mixed);
        assert!(!actual.is_empty());
        assert_eq!(actual, for_rule(&verdicts("low-advise.yml", Some(effort))));
    }
}

#[test]
fn configured_messages_do_not_change_legacy_rule_behavior_or_suppression() {
    let low = report("custom.yml", None);
    let max = report("custom.yml", Some("max"));
    assert_semantics(&low, "ignore");
    // Existing max ignores RuleDef.message for these two rules; low preserves it.
    assert_eq!(low["rules"], max["rules"]);
    assert!(low["rules"][0]["message"]
        .as_str()
        .unwrap()
        .contains("SELECT *"));
    assert!(low["rules"][3]["message"]
        .as_str()
        .unwrap()
        .contains("deleted_at IS NULL"));
}

#[test]
fn sql_policy_effort_check_json_snapshot() {
    let cases: Vec<_> = ["low-report", "low-advise", "low-ignore", "mixed"]
        .into_iter()
        .map(|name| (name, root(), root().join(format!("{name}.yml"))))
        .collect();
    super::check_json_snapshot::assert_saved_fixture("sql_policy_effort", &cases);
}
