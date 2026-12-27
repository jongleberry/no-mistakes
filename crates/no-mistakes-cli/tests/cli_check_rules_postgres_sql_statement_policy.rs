use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture(scenario: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-sql-statement-policy/fixture")
            .join(scenario),
    )
}

fn check_fixture_config(root: &PathBuf) -> Output {
    Command::new(bin())
        .args(["check", "--root"])
        .arg(root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

const RULE: &str = "postgres-sql-statement-policy";

#[test]
fn postgres_sql_statement_policy_fails_for_create_table() {
    let root = fixture("fail");
    let out = check_fixture_config(&root);
    let body = stdout(&out);
    assert!(!out.status.success(), "expected exit 1: {body}");
    assert!(body.contains(RULE), "{body}");
    assert!(body.contains("CREATE TABLE"), "{body}");
}

#[test]
fn postgres_sql_statement_policy_fails_for_default_kinds() {
    let root = fixture("fail-kinds");
    let out = check_fixture_config(&root);
    let body = stdout(&out);
    assert!(!out.status.success(), "expected exit 1: {body}");
    assert!(body.contains("ALTER TABLE"), "{body}");
    assert!(body.contains("TRUNCATE"), "{body}");
}

#[test]
fn postgres_sql_statement_policy_fails_inside_do_block() {
    let root = fixture("fail-do-block");
    let out = check_fixture_config(&root);
    let body = stdout(&out);
    assert!(!out.status.success(), "expected exit 1: {body}");
    assert!(body.contains(RULE), "{body}");
}

#[test]
fn postgres_sql_statement_policy_passes_inserts() {
    let root = fixture("pass");
    let out = check_fixture_config(&root);
    assert!(out.status.success(), "exit non-zero: {}", stdout(&out));
}

#[test]
fn postgres_sql_statement_policy_json_has_rule_id() {
    let root = fixture("fail");
    let out = Command::new(bin())
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let body = stdout(&out);
    assert!(body.contains(RULE), "{body}");
    assert!(!out.status.success());
}

#[test]
fn postgres_sql_statement_policy_filesystem_runner_discovers_files() {
    let root = fixture("fail");
    let findings = no_mistakes::codebase::rules::run_filesystem_rules(&root, None).unwrap();
    let body = format!("{findings:?}");
    assert!(!findings.is_empty(), "expected findings");
    assert!(
        findings.iter().any(|finding| {
            finding.rule == no_mistakes::codebase::rules::POSTGRES_SQL_STATEMENT_POLICY
        }),
        "{body}"
    );
}

#[test]
fn aggregate_runner_reports_scoped_embedded_executors() {
    let root = fixture("embedded");
    let findings = no_mistakes::codebase::rules::run_filesystem_rules(&root, None).unwrap();
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(findings
        .iter()
        .all(|finding| finding.file == "policy.test.ts"));
}

#[test]
fn expanded_ddl_and_settings_are_available_through_cli() {
    let root = fixture("expanded");
    let out = check_fixture_config(&root);
    let body = stdout(&out);
    assert!(!out.status.success(), "{body}");
    for expected in [
        "CREATE DATABASE",
        "ALTER SYSTEM",
        "DROP TYPE",
        "session_replication_role",
        "embedded.test.ts",
    ] {
        assert!(body.contains(expected), "missing {expected}: {body}");
    }
}

#[test]
fn unknown_statement_group_is_a_cli_configuration_error() {
    let out = check_fixture_config(&fixture("unknown-kind"));
    let body = format!("{}{}", stdout(&out), String::from_utf8_lossy(&out.stderr));
    assert!(!out.status.success());
    assert!(
        body.contains("unknown bannedStatements kind or group `dml`"),
        "{body}"
    );
}

#[test]
fn typed_executor_parameters_preserve_named_executor_policy_at_each_effort() {
    let root = fixture("typed-executor-parity");
    for effort in ["max", "low"] {
        let output = Command::new(bin())
            .args(["check", "--root"])
            .arg(&root)
            .args(["--format", "json", "--effort", effort])
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.code(), Some(1), "{effort}: {report}");
        let warnings = report["warnings"].as_array().unwrap();
        assert_eq!(warnings.is_empty(), effort == "max", "{report}");
        if effort == "low" {
            assert!(
                warnings
                    .iter()
                    .any(|warning| warning.as_str().unwrap().contains(
                        "postgres-sql-statement-policy: requested effort low; effective effort max"
                    )),
                "{report}"
            );
        }
        let mut actual = report["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| {
                (
                    finding["rule"].as_str().unwrap().to_string(),
                    finding["line"].as_u64().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        actual.sort();
        let mut expected = Vec::new();
        for line in [6, 11, 16, 26] {
            expected.push((RULE.to_string(), line));
        }
        for line in [7, 12, 17, 27] {
            expected.push(("postgres-no-offset".to_string(), line));
        }
        for line in [6, 7, 11, 12, 16, 17, 26, 27] {
            expected.push(("postgres-require-query-annotation".to_string(), line));
        }
        for line in [31, 32, 33] {
            expected.push(("postgres-no-generated-column-writes".to_string(), line));
        }
        expected.sort();
        assert_eq!(actual, expected, "{effort}: {report}");
    }
}

#[test]
fn typed_executor_parameters_require_configured_import_identity_at_low_effort() {
    let output = check_fixture_config(&fixture("typed-executor-negative"));
    assert!(output.status.success(), "{}", stdout(&output));
}

#[test]
fn postgres_sql_statement_policy_accepts_supported_forms_but_still_bans_create_table() {
    let root = fixture("supported-forms");
    let output = Command::new(bin())
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{report}");
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["rule"], RULE, "{report}");
    assert_eq!(findings[0]["target"], "CREATE TABLE", "{report}");
    assert!(
        findings[0]["message"]
            .as_str()
            .unwrap()
            .contains("CREATE TABLE"),
        "{report}"
    );
    let advisory_targets = report["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|advisory| advisory["target"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        advisory_targets,
        ["CREATE USER supabase_auth_admin NOINHERIT CREATEROLE LOGIN NOREPLICATION"],
        "{report}"
    );
}

#[test]
fn postgres_sql_statement_policy_keeps_malformed_sql_under_each_policy() {
    for (scenario, expected_field) in [
        ("parse-failure-report", "rules"),
        ("parse-failure-advise", "advisories"),
        ("parse-failure-ignore", "ignore"),
    ] {
        let root = fixture(scenario);
        let output = Command::new(bin())
            .args(["check", "--root"])
            .arg(&root)
            .arg("--config")
            .arg(root.join(".no-mistakes.yml"))
            .args(["--format", "json"])
            .output()
            .unwrap();
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        if expected_field == "ignore" {
            assert!(output.status.success(), "{scenario}: {report}");
            assert_eq!(
                report["rules"],
                serde_json::json!([]),
                "{scenario}: {report}"
            );
            assert_eq!(
                report["advisories"],
                serde_json::json!([]),
                "{scenario}: {report}"
            );
            continue;
        }
        let other_field = if expected_field == "rules" {
            "advisories"
        } else {
            "rules"
        };
        assert_eq!(
            report[other_field],
            serde_json::json!([]),
            "{scenario}: {report}"
        );
        let findings = report[expected_field].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{scenario}: {report}");
        assert_eq!(findings[0]["rule"], RULE, "{scenario}: {report}");
        assert!(
            findings[0]["target"]
                .as_str()
                .unwrap()
                .starts_with("CREATE TABLE malformed"),
            "{scenario}: {report}"
        );
        assert!(
            findings[0]["message"]
                .as_str()
                .unwrap()
                .contains("could not be analyzed"),
            "{scenario}: {report}"
        );
        assert_eq!(
            output.status.success(),
            expected_field == "advisories",
            "{scenario}: {report}"
        );
    }
}

#[test]
fn malformed_for_header_preserves_its_original_range_text_in_the_diagnostic() {
    let root = fixture("parse-failure-range-report");
    let output = Command::new(bin())
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(!output.status.success(), "{report}");
    let findings = report["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["rule"], RULE, "{report}");
    let message = findings[0]["message"].as_str().unwrap();
    assert!(message.contains("1..array_length"), "{report}");
    assert!(!message.contains("1. ."), "{report}");
}

#[test]
fn valid_schema_utility_compatibility_is_shared_by_both_rules() {
    let root = fixture("compatibility-clear");
    let output = Command::new(bin())
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--effort", "max", "--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(output.status.success(), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]));
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 2, "{report}");
    for rule in [RULE, "postgres-require-named-constraints"] {
        let own: Vec<_> = advisories
            .iter()
            .filter(|finding| finding["rule"] == rule)
            .collect();
        assert_eq!(own.len(), 1, "{report}");
        assert!(
            own[0]["target"]
                .as_str()
                .unwrap()
                .starts_with("CREATE USER"),
            "{report}"
        );
    }
    assert!(advisories
        .iter()
        .all(|finding| !finding["message"].as_str().unwrap().contains("1. .")));
}

#[test]
fn nested_options_include_skips_unparseable_sql_outside_scope() {
    let root = fixture("nested-unparseable-outside");
    let output = Command::new(bin())
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join(".no-mistakes.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let body = report.to_string();
    assert!(
        !body.contains("outside/broken.sql"),
        "unparseable SQL outside options.include must not be diagnosed: {report}"
    );
    assert!(output.status.success(), "{report}");
    assert_eq!(report["rules"], serde_json::json!([]), "{report}");
    assert_eq!(report["advisories"], serde_json::json!([]), "{report}");
}

#[test]
fn issue_8496_raw_sql_literals_check_json_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let root = rules_path(RULE, "fixture", "issue-8496");
    let cases = [
        ("off", "issue-8496-off.yml"),
        ("on", "issue-8496-on.yml"),
        ("with_executors", "issue-8496-with-executors.yml"),
        ("projects", "issue-8496-projects.yml"),
        ("broken", "issue-8496-broken.yml"),
        ("invalid_exempt", "issue-8496-invalid-exempt.yml"),
    ]
    .map(|(label, config)| (label, root.clone(), rules_path(RULE, "configs", config)));
    let reports =
        assert_saved_fixture_report("postgres_sql_statement_policy_issue_8496", &cases, &[], &[]);

    assert_eq!(reports["off"]["exitCode"], 0);
    assert_eq!(reports["off"]["report"]["rules"], serde_json::json!([]));
    assert!(reports["off"]["report"].get("incomplete").is_none());

    assert_eq!(reports["on"]["exitCode"], 1);
    let on_findings = reports["on"]["report"]["rules"].as_array().unwrap();
    assert!(
        on_findings
            .iter()
            .all(|f| f["rule"] == RULE && f["target"] == "raw-sql-literal"),
        "{on_findings:#?}"
    );
    assert!(
        !on_findings.iter().any(|f| matches!(
            f["file"].as_str(),
            Some("tests/excluded.test.ts" | "src/runtime.ts" | "tests/suppressed-file.test.ts")
        )),
        "excluded or suppressed file reported: {on_findings:#?}"
    );
    assert!(reports["on"]["report"].get("incomplete").is_none());

    assert_eq!(reports["with_executors"]["exitCode"], 1);
    let exec_findings = reports["with_executors"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(exec_findings.len(), 6, "{exec_findings:#?}");
    assert_eq!(
        exec_findings
            .iter()
            .filter(|f| f["target"] == "raw-sql-literal")
            .count(),
        2,
        "{exec_findings:#?}"
    );

    assert_eq!(reports["projects"]["exitCode"], 1);
    let project_findings = reports["projects"]["report"]["rules"].as_array().unwrap();
    assert_eq!(project_findings.len(), 1, "{project_findings:#?}");
    assert_eq!(
        project_findings[0]["file"],
        "packages/api/tests/api.test.ts"
    );

    assert_eq!(reports["broken"]["exitCode"], 1);
    let incomplete = reports["broken"]["report"]["incomplete"]
        .as_array()
        .unwrap();
    assert_eq!(incomplete.len(), 1, "{incomplete:#?}");
    assert_eq!(incomplete[0]["consumer"], RULE);
    assert_eq!(incomplete[0]["file"], "broken/unparseable.test.ts");

    assert_eq!(reports["invalid_exempt"]["exitCode"], 2);
    assert!(reports["invalid_exempt"]["report"].is_null());
    assert!(reports["invalid_exempt"]["stderr"]
        .as_str()
        .unwrap()
        .contains("rawSqlExemptCalls"));
}

#[test]
fn issue_8496_raw_sql_literals_with_playwright_collection_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

    let root = rules_path(RULE, "fixture", "issue-8496-playwright");
    let cases = [
        ("off", "issue-8496-playwright-off.yml"),
        ("on", "issue-8496-playwright-on.yml"),
        ("unloadable_off", "issue-8496-playwright-unloadable-off.yml"),
        ("unloadable_on", "issue-8496-playwright-unloadable-on.yml"),
    ]
    .map(|(label, config)| (label, root.clone(), rules_path(RULE, "configs", config)));
    let name = "postgres_sql_statement_policy_issue_8496_playwright";
    let reports = assert_saved_fixture_report(name, &cases, &[], &[]);

    for label in ["on", "unloadable_on"] {
        let findings = reports[label]["report"]["rules"].as_array().unwrap();
        assert!(
            findings.iter().any(|f| f["file"] == "src/queries.ts"),
            "{label}: {findings:#?}"
        );
    }
}

#[test]
fn postgres_sql_statement_policy_bans_column_settings_by_default() {
    let out = check_fixture_config(&fixture("fail-column-settings"));
    let body = stdout(&out);
    assert_eq!(out.status.code(), Some(1), "{body}");
    for line in 1..=5 {
        assert!(
            body.contains(&format!(
                "sql/settings.sql:{line} SQL files matching this rule must not use ALTER TABLE"
            )),
            "{body}"
        );
    }
    assert!(!body.contains("could not be analyzed"), "{body}");
}
