use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::process::{Command, Output};

const RULE: &str = "postgres-materialized-view-shape";

fn fixture(name: &str) -> PathBuf {
    rules_path(RULE, "fixture", name)
}

fn config(name: &str) -> PathBuf {
    rules_path(RULE, "configs", name)
}

fn run(root: &str, options: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "2", "check", "--root"])
        .arg(fixture(root))
        .arg("--config")
        .arg(config(options))
        .args(["--format", "json"])
        .output()
        .unwrap()
}

fn report(root: &str, options: &str) -> Value {
    let output = run(root, options);
    assert!(
        output.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn targets(report: &Value) -> BTreeSet<&str> {
    report["advisories"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|finding| finding["target"].as_str())
        .collect()
}

#[test]
fn postgres_materialized_view_shape_check_json_snapshot() {
    let cases = [
        ("default_errors", "fail", "default.yml"),
        ("explicit_error_severity", "fail", "error.yml"),
        ("advisory_severity", "fail", "advisory.yml"),
        ("index_and_identity_edges", "edges", "edges.yml"),
        ("compliant", "pass", "pass.yml"),
        ("lookup_windows", "lookup-windows", "advisory.yml"),
        ("lookup_windows_off", "lookup-windows", "off.yml"),
        ("ordering_catalog", "ordering", "default.yml"),
        ("table_view_identity", "collision", "collision.yml"),
        ("legacy_index_data", "legacy-index-data", "advisory.yml"),
        ("empty_index_data", "empty-index-data", "advisory.yml"),
        ("line_disable", "line-disable", "advisory.yml"),
        ("view_read_path", "view-read-path", "advisory.yml"),
        ("mixed_severities", "mixed", "mixed.yml"),
        ("excluded_error_application", "mixed", "excluded-error.yml"),
        ("zero_additional", "fail", "zero-additional.yml"),
        ("two_additional", "fail", "two-additional.yml"),
        (
            "unconfigured_window_function",
            "fail",
            "no-window-functions.yml",
        ),
        ("no_base_allow", "fail", "no-base-allow.yml"),
        ("allow_view", "fail", "allow.yml"),
        ("suppressed", "suppressed", "suppressed.yml"),
        ("off", "fail", "off.yml"),
    ]
    .map(|(label, root, options)| (label, fixture(root), config(options)));
    assert_saved_fixture("postgres_materialized_view_shape", &cases);
}

#[test]
fn postgres_materialized_view_migration_replay_check_json_snapshot() {
    let scopes = fixture("query-scopes");
    assert_saved_fixture(
        "postgres_materialized_query_scopes",
        &[
            ("scopes", scopes.clone(), scopes.join(".no-mistakes.yml")),
            (
                "combined_gaps",
                fixture("combined-gaps"),
                scopes.join(".no-mistakes.yml"),
            ),
        ],
    );
    let root = fixture("migration-replay");
    let renames = fixture("migration-renames");
    let grouped = fixture("grouped-view-outputs");
    let defaults = fixture("defaulted-view-overloads");
    assert_saved_fixture(
        "postgres_materialized_view_migration_replay",
        &[
            (
                "defaults",
                defaults.clone(),
                defaults.join(".no-mistakes.yml"),
            ),
            ("grouped", grouped.clone(), grouped.join(".no-mistakes.yml")),
            ("migrations", root.clone(), root.join(".no-mistakes.yml")),
            (
                "with_conditional_guard",
                root.clone(),
                root.join("guarded.yml"),
            ),
            (
                "renamed_views",
                renames.clone(),
                renames.join(".no-mistakes.yml"),
            ),
        ],
    );
}

#[test]
fn migration_diagnostics_escape_ci_delimiters_in_cli_output() {
    let root = fixture("migration-diagnostic-output");
    let mut json = None;
    for format in ["json", "md", "yml"] {
        let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args(["check", "--root"])
            .arg(&root)
            .args(["--format", format, "--lock-timeout", "0"])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(1), "{output:?}");

        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        for stream in [&stdout, &stderr] {
            assert!(
                !stream
                    .lines()
                    .any(|line| line.trim_start().starts_with("::")),
                "{format}: {stream}"
            );
            assert!(!stream.contains("##["), "{format}: {stream}");
        }
        assert_eq!(
            stderr.matches("conditional ALTER TABLE statement").count(),
            2,
            "{format}: {stderr}"
        );
        match format {
            "json" => json = Some(serde_json::from_str::<Value>(&stdout).unwrap()),
            "yml" => assert_eq!(
                serde_yaml::from_str::<Value>(&stdout).unwrap(),
                *json.as_ref().unwrap()
            ),
            _ => assert!(
                stdout.contains(r"report\\u{3a}\:marker\\u{23}\#\[draft"),
                "{stdout}"
            ),
        }
    }
    let report = json.unwrap();
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["message"]
                .as_str()
                .unwrap()
                .contains("report::marker##[draft")
        }),
        "{report}"
    );
    assert!(
        report["rules"].as_array().unwrap().iter().any(|finding| {
            finding["message"]
                .as_str()
                .unwrap()
                .contains("Review app::guide\u{7f}\u{85}\u{2028}\u{2029}")
        }),
        "{report}"
    );
    let message = report["incomplete"][0]["message"].as_str().unwrap();
    assert!(message.contains("guard##[draft.sql"), "{report}");
    let warnings = report["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|warning| warning == message),
        "{report}"
    );
    assert!(
        warnings
            .iter()
            .any(|warning| warning.as_str().unwrap().contains("review::marker")),
        "{report}"
    );
}

include!("cli_postgres_snapshot_materialized_view_shape/configuration.rs");

include!("cli_postgres_snapshot_materialized_view_shape/severity_and_coverage.rs");

include!("cli_postgres_snapshot_materialized_view_shape/bounds_and_indexes.rs");
