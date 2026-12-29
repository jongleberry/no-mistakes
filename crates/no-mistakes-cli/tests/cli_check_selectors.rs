use super::check_json_snapshot::assert_saved_fixture_with_env_and_args;
use std::path::PathBuf;
use std::process::{Command, Output};

fn fixture_root(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-selectors/fixture")
            .join(name),
    )
}

fn run_cli(root: &PathBuf, extra: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "check", "--root"])
        .arg(root)
        .args(extra)
        .output()
        .expect("run no-mistakes check")
}

#[test]
fn check_selectors_only_schema_catalog_json_snapshot() {
    let mixed = fixture_root("mixed");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_only_schema_catalog",
        &[("mixed", mixed, PathBuf::new())],
        &[],
        &["--only", "requires:schemaCatalogPath"],
    );
}

#[test]
fn check_selectors_skip_schema_catalog_json_snapshot() {
    let mixed = fixture_root("mixed");
    let missing = fixture_root("missing-catalog");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_skip_schema_catalog",
        &[
            ("mixed", mixed, PathBuf::new()),
            ("missing_catalog", missing, PathBuf::new()),
        ],
        &[],
        &["--skip", "requires:schemaCatalogPath"],
    );
}

#[test]
fn check_selectors_rule_id_json_snapshot() {
    let mixed = fixture_root("mixed");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_rule_id",
        &[("only_object_naming", mixed, PathBuf::new())],
        &[],
        &["--only", "postgres-object-naming"],
    );
}

#[test]
fn check_selectors_skip_wins_over_only_json_snapshot() {
    let mixed = fixture_root("mixed");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_skip_wins_over_only",
        &[("mixed", mixed, PathBuf::new())],
        &[],
        &[
            "--only",
            "requires:schemaCatalogPath",
            "--skip",
            "postgres-object-naming",
        ],
    );
}

#[test]
fn check_selectors_skip_group_postgres_json_snapshot() {
    let mixed = fixture_root("mixed");
    let missing = fixture_root("missing-catalog");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_skip_group_postgres",
        &[
            ("mixed", mixed, PathBuf::new()),
            ("missing_catalog", missing, PathBuf::new()),
        ],
        &[],
        &["--skip", "group:postgres"],
    );
}

#[test]
fn check_selectors_unknown_selector_json_snapshot() {
    let mixed = fixture_root("mixed");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_unknown_rule",
        &[("unknown_rule", mixed.clone(), PathBuf::new())],
        &[],
        &["--only", "postgres-object-namng"],
    );
    assert_saved_fixture_with_env_and_args(
        "check_selectors_unknown_requirement",
        &[("unknown_requirement", mixed.clone(), PathBuf::new())],
        &[],
        &["--skip", "requires:database"],
    );
    assert_saved_fixture_with_env_and_args(
        "check_selectors_unknown_group",
        &[("unknown_group", mixed, PathBuf::new())],
        &[],
        &["--skip", "group:unknown-group"],
    );
}

#[test]
fn check_selectors_escape_rule_id_control_characters_on_one_line() {
    assert_escaped_selector_diagnostic(
        "postgres-object-namng\u{1b}\n\u{2028}\u{2029}",
        r"unknown rule selector `postgres-object-namng\u{1b}\n\u{2028}\u{2029}`",
    );
}

#[test]
fn check_selectors_escape_group_control_characters_on_one_line() {
    assert_escaped_selector_diagnostic(
        "group:unknown\u{1b}\n\u{2028}\u{2029}",
        r"unknown rule group `unknown\u{1b}\n\u{2028}\u{2029}` in selector `group:unknown\u{1b}\n\u{2028}\u{2029}`",
    );
}

#[test]
fn check_selectors_escape_requirement_control_characters_on_one_line() {
    assert_escaped_selector_diagnostic(
        "requires:unknown\u{1b}\n\u{2028}\u{2029}",
        r"unknown rule requirement `unknown\u{1b}\n\u{2028}\u{2029}` in selector `requires:unknown\u{1b}\n\u{2028}\u{2029}`",
    );
}

#[test]
fn check_selectors_keep_ordinary_rule_suggestions() {
    let root = fixture_root("mixed");
    let out = run_cli(&root, &["--only", "postgres-object-namng"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("Did you mean `postgres-object-naming`?"),
        "{err:?}"
    );
}

fn assert_escaped_selector_diagnostic(selector: &str, expected: &str) {
    let root = fixture_root("mixed");
    let out = run_cli(&root, &["--only", selector]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{err:?}");
    assert!(out.stdout.is_empty(), "{err:?}");
    assert_eq!(err.lines().count(), 1, "{err:?}");
    assert!(err.contains(expected), "{err:?}");
}

#[test]
fn check_selectors_human_and_markdown_outputs_report_skipped_summary() {
    let mixed = fixture_root("mixed");
    let human = run_cli(&mixed, &["--skip", "requires:schemaCatalogPath"]);
    assert_eq!(human.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&human.stdout);
    let skipped_lines: Vec<_> = stdout
        .lines()
        .filter(|line| line.starts_with("skipped "))
        .collect();
    assert_eq!(
        skipped_lines,
        vec![
            "skipped 2 rules (skip: requires:schemaCatalogPath): postgres-column-naming, postgres-object-naming"
        ],
        "{stdout}"
    );

    let only_human = run_cli(
        &mixed,
        &[
            "--only",
            "requires:schemaCatalogPath",
            "--skip",
            "postgres-object-naming",
        ],
    );
    assert_eq!(only_human.status.code(), Some(1));
    let only_stdout = String::from_utf8_lossy(&only_human.stdout);
    assert!(
        only_stdout.lines().any(|line| {
            line == "skipped 2 rules (only: requires:schemaCatalogPath; skip: postgres-object-naming): agents-md-max-size, postgres-object-naming"
        }),
        "{only_stdout}"
    );

    let single_human = run_cli(&mixed, &["--only", "requires:schemaCatalogPath"]);
    assert_eq!(single_human.status.code(), Some(1));
    let single_stdout = String::from_utf8_lossy(&single_human.stdout);
    assert!(
        single_stdout.lines().any(|line| {
            line == "skipped 1 rule (only: requires:schemaCatalogPath): agents-md-max-size"
        }),
        "{single_stdout}"
    );

    let baseline = run_cli(&mixed, &[]);
    assert_eq!(baseline.status.code(), Some(1));
    let baseline_stdout = String::from_utf8_lossy(&baseline.stdout);
    assert!(!baseline_stdout.contains("skipped "), "{baseline_stdout}");

    let md = run_cli(
        &mixed,
        &["--format", "md", "--skip", "requires:schemaCatalogPath"],
    );
    assert_eq!(md.status.code(), Some(1));
    let md_stdout = String::from_utf8_lossy(&md.stdout);
    assert!(md_stdout.contains("## skippedRules"), "{md_stdout}");
    assert!(
        md_stdout.contains("- `postgres-object-naming` (requires:schemaCatalogPath)"),
        "{md_stdout}"
    );
}

#[test]
fn check_selectors_missing_catalog_and_all_skipped_and_directive_hygiene() {
    let missing = fixture_root("missing-catalog");
    let without = run_cli(&missing, &["--format", "json"]);
    assert_eq!(without.status.code(), Some(1));
    let report: serde_json::Value = serde_json::from_slice(&without.stdout).unwrap();
    assert!(
        !report["incomplete"].as_array().unwrap().is_empty(),
        "{report}"
    );
    assert!(report.get("skippedRules").is_none(), "{report}");

    let all_skipped = run_cli(
        &missing,
        &[
            "--format",
            "json",
            "--skip",
            "agents-md-max-size",
            "--skip",
            "requires:schemaCatalogPath",
        ],
    );
    assert_eq!(all_skipped.status.code(), Some(0));
    let report: serde_json::Value = serde_json::from_slice(&all_skipped.stdout).unwrap();
    assert_eq!(report["skippedRules"].as_array().unwrap().len(), 2);

    let hygiene = fixture_root("directive-hygiene");
    let skipped = run_cli(
        &hygiene,
        &["--format", "json", "--skip", "requires:schemaCatalogPath"],
    );
    assert_eq!(
        skipped.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&skipped.stdout),
        String::from_utf8_lossy(&skipped.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&skipped.stdout).unwrap();
    assert_eq!(report["rules"].as_array().unwrap().len(), 0, "{report}");
    assert_eq!(
        report["advisories"].as_array().unwrap().len(),
        0,
        "{report}"
    );
    assert_eq!(
        report["skippedRules"],
        serde_json::json!([{
            "reason": "matched-skip",
            "rule": "postgres-object-naming",
            "selector": "requires:schemaCatalogPath",
        }])
    );
}

#[path = "cli_check_selectors/review.rs"]
mod review;

#[test]
fn check_selectors_audit_files_reopened_only_by_a_skipped_application() {
    let root = fixture_root("reopened-audit");
    assert_saved_fixture_with_env_and_args(
        "check_selectors_reopened_audit",
        &[("reopened_audit", root, PathBuf::new())],
        &[],
        &["--skip", "no-empty-or-comments-only-files"],
    );
}

fn partial_report(extra: &[&str]) -> serde_json::Value {
    let output = run_cli(&fixture_root("partial"), extra);
    serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|_| panic!("check failed: {}", String::from_utf8_lossy(&output.stderr)))
}

#[test]
fn check_files_matches_full_findings_and_suppression_for_named_files() {
    let full = partial_report(&["--json", "--include-suppressed"]);
    assert!(full.get("partial").is_none());
    assert!(full.get("skippedRules").is_none());
    assert!(full.get("incomplete").is_none(), "{full}");
    let partial = partial_report(&[
        "--json",
        "--include-suppressed",
        "--files",
        "changed.test.ts",
        "--files",
        "clean.test.ts",
        "--files",
        "./changed.test.ts",
    ]);
    assert_eq!(partial["partial"], true);
    assert!(partial.get("incomplete").is_none(), "{partial}");
    for key in ["rules", "suppressed"] {
        let rows = full[key].as_array().unwrap();
        let expected: Vec<_> = rows
            .iter()
            .filter(|r| r["file"] == "changed.test.ts")
            .collect();
        assert_eq!(expected.len(), 1, "{full}");
        assert_eq!(expected[0]["rule"], "test-fixture-size-cap");
        assert_eq!(partial[key], serde_json::json!(expected));
    }
    assert!(full["rules"]
        .as_array()
        .unwrap()
        .iter()
        .any(|r| r["rule"] == "unused-disable-directive"));
    assert_eq!(
        partial["skippedRules"],
        serde_json::json!([
            {"rule":"postgres-object-naming","reason":"requires-full-check","selector":"requires a full check"},
            {"rule":"unique-exports","reason":"requires-full-check","selector":"requires a full check"}
        ])
    );
}

#[test]
fn check_files_skips_missing_workflow_and_labels_clean_results() {
    let clean = partial_report(&[
        "--json",
        "--files",
        "clean.test.ts",
        "--config",
        "required.yml",
    ]);
    assert_eq!(clean["partial"], true);
    assert_eq!(clean["rules"], serde_json::json!([]));
    assert!(clean.get("incomplete").is_none(), "{clean}");
    assert_eq!(
        clean["skippedRules"][0]["rule"],
        "github-actions-no-required-pr-path-filters"
    );
    assert_eq!(clean["skippedRules"][0]["reason"], "outside-file-selection");
    let output = run_cli(
        &fixture_root("partial"),
        &["--files", "clean.test.ts", "--format", "human"],
    );
    assert!(output.status.success(), "{output:?}");
    let human = String::from_utf8(output.stdout).unwrap();
    assert!(human.contains("Partial check"), "{human}");
    assert!(
        human.contains("unique-exports (requires a full check)"),
        "{human}"
    );
}

#[test]
fn check_files_rejects_invalid_paths_before_analysis() {
    for (file, message) in [
        ("missing.ts", "cannot check file"),
        ("../mixed/schema.json", "outside the project root"),
        (".", "regular file"),
        (".no-mistakes.yml", "requires a full check"),
    ] {
        let output = run_cli(&fixture_root("partial"), &["--files", file]);
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(message),
            "{output:?}"
        );
    }
}

#[test]
fn check_files_lists_every_skipped_mode_even_when_nothing_runs() {
    let report = partial_report(&[
        "--json",
        "--config",
        "modes.yml",
        "--files",
        "clean.test.ts",
    ]);
    assert_eq!(report["partial"], true);
    assert!(report.get("incomplete").is_none(), "{report}");
    let skipped = report["skippedRules"].as_array().unwrap();
    let ids: Vec<_> = skipped
        .iter()
        .map(|row| row["rule"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "github-actions-runner-policy",
            "github-actions-step-timeouts",
            "integration",
            "markdown-structure-budget",
            "package-json-registry-only",
            "pnpm-overrides-ban",
            "queues-check",
            "shellcheck-runner",
            "test-fixture-size-cap",
        ]
    );
    assert!(skipped[..8]
        .iter()
        .all(|r| r["reason"] == "requires-full-check"));
    assert_eq!(skipped[8]["reason"], "outside-file-selection");
}

#[test]
fn check_files_preserves_explicit_selector_reasons_and_rejects_custom_config() {
    let report = partial_report(&[
        "--json",
        "--files",
        "clean.test.ts",
        "--only",
        "unique-exports",
        "--skip",
        "unique-exports",
    ]);
    assert_eq!(report["partial"], true);
    let skips = report["skippedRules"].as_array().unwrap();
    assert_eq!(skips[0]["reason"], "excluded-by-only");
    assert_eq!(skips[2]["reason"], "matched-skip");
    let output = run_cli(
        &fixture_root("partial"),
        &["--config", "required.yml", "--files", "required.yml"],
    );
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires a full check"));
}

#[path = "cli_check_selectors/files.rs"]
mod named_files;
