use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

#[path = "cli_check_unused_allow_entries/deleted_files.rs"]
mod deleted_files;

#[test]
fn unused_allow_entries_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/unused-allow-entries");
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut cases = vec![
        ("query", root, PathBuf::new()),
        (
            "exclude",
            repository.join("test-cases/check/unused-exclude/fixture"),
            PathBuf::new(),
        ),
        (
            "explicit_inputs",
            repository.join("test-cases/check/unused-exclude/fixture"),
            repository.join("test-cases/check/unused-exclude/fixture/inputs.yml"),
        ),
        (
            "other_lists",
            repository.join("fixtures/rules/unused-allow-other"),
            PathBuf::new(),
        ),
        (
            "forbidden_dependencies",
            repository.join("fixtures/rules/unused-allow-forbidden"),
            PathBuf::new(),
        ),
    ];
    for rule in [
        "csharp-no-async-void-delegate",
        "swift-no-raw-print",
        "swift-viewmodel-main-actor",
        "no-raw-ephemeral-port",
        "no-test-git-sha",
        "no-git-identity-mutation",
        "package-json-required-fields",
    ] {
        cases.push((
            rule,
            repository.join(format!("test-cases/rules/{rule}/fixture/allow-audit")),
            PathBuf::new(),
        ));
    }
    cases.push((
        "container-image-policy",
        repository.join("test-cases/rules/container-image-policy/fixture/allow-audit"),
        PathBuf::new(),
    ));
    cases.push((
        "github-actions-cache-key-policy",
        repository.join("test-cases/rules/github-actions-cache-key-policy/fixture/allow-audit"),
        PathBuf::new(),
    ));
    cases.push((
        "test-email-domain-policy",
        repository.join("test-cases/rules/test-email-domain-policy/unit-fixture/allow-audit"),
        PathBuf::new(),
    ));
    assert_saved_fixture("unused_allow_entries", &cases);
}

#[test]
fn unused_allow_string_locations_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/unused-allow-string-locations");
    assert_saved_fixture(
        "unused_allow_string_locations",
        &[("long_config", root, PathBuf::new())],
    );
}

#[test]
fn unused_allow_policy_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/unused-allow-entries");
    let cases: Vec<_> = [
        "advise",
        "report",
        "ignore",
        "advise-violation",
        "report-violation",
        "ignore-violation",
        "report-narrowed",
        "report-advisory",
    ]
    .into_iter()
    .map(|policy| (policy, root.clone(), root.join(format!("{policy}.yml"))))
    .collect();
    assert_saved_fixture("unused_allow_policy", &cases);
}

#[test]
fn unused_allow_empty_files_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/no-empty-or-comments-only-files/fixture/allow-audit");
    let cases: Vec<_> = [
        ".no-mistakes.yml",
        "partial.yml",
        "failed.yml",
        "overlap.yml",
    ]
    .into_iter()
    .map(|name| (name, root.clone(), root.join(name)))
    .collect();
    assert_saved_fixture("unused_allow_empty_files", &cases);
}

#[test]
fn unused_allow_postgres_patterns_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/postgres-pattern-exceptions");
    let cases: Vec<_> = [
        "report.yml",
        "excluded.yml",
        "partial.yml",
        "failed.yml",
        "no-columns.yml",
        "column-selection.yml",
    ]
    .into_iter()
    .map(|name| (name, root.clone(), root.join(name)))
    .collect();
    assert_saved_fixture("unused_allow_postgres_patterns", &cases);
}

#[test]
fn postgres_enum_allowance_audit_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/postgres-enum-allowance-audit");
    let cases = [
        ("table_audits", root.clone(), PathBuf::new()),
        ("unknown_path", root.clone(), root.join("unknown-path.yml")),
        ("enum_naming", root.clone(), root.join("enum-naming.yml")),
        (
            "enum_creation",
            root.clone(),
            root.join("enum-creation.yml"),
        ),
    ];
    assert_saved_fixture("postgres_enum_allowance_audit", &cases);
}

#[test]
fn unused_allow_postgres_names_and_sweeps_check_json_snapshot() {
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut cases = Vec::new();
    for (rule, scenarios) in [
        (
            "postgres-object-naming",
            &["used", "stale", "overlap", "partial", "disabled", "invalid"][..],
        ),
        (
            "postgres-sql-shape-policy",
            &[
                "used",
                "stale",
                "overlap",
                "parse-failure",
                "disabled",
                "unrecoverable",
                "embedded-used",
                "embedded-stale",
                "embedded-parse-failure",
                "typescript-parse-failure",
                "fragment-unrecoverable",
                "filtered",
                "empty",
                "low-effort",
            ][..],
        ),
    ] {
        for scenario in scenarios {
            let prefix = if rule == "postgres-object-naming" {
                "ignore-patterns"
            } else {
                "ignore-tables"
            };
            let root = repository.join(format!(
                "test-cases/rules/{rule}/fixture/{prefix}-{scenario}"
            ));
            cases.push((format!("{rule}/{scenario}"), root, PathBuf::new()));
        }
    }
    let cases: Vec<_> = cases
        .iter()
        .map(|(label, root, config)| (label.as_str(), root.clone(), config.clone()))
        .collect();
    assert_saved_fixture("unused_allow_postgres_names_and_sweeps", &cases);
}

#[test]
fn unused_allow_missing_files_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/unused-allow-missing/fixture");
    let cases: Vec<_> = [
        ".no-mistakes.yml",
        "ignore.yml",
        "narrowed.yml",
        "advise.yml",
        "migrations.yml",
        "storybook.yml",
        "storybook-alias.yml",
        "steps.yml",
        "disabled.yml",
        "trimmed.yml",
        "hash-selectors.yml",
        "windows.yml",
        "functions.yml",
        "gates.yml",
        "options-narrowed.yml",
        "indices.yml",
        "storybook-dotted.yml",
        "implicit-root.yml",
        "empty-scope.yml",
        "empty-ignore-invalid.yml",
        "empty-report-invalid.yml",
    ]
    .into_iter()
    .map(|name| (name, root.clone(), root.join(name)))
    .collect();
    assert_saved_fixture("unused_allow_missing_files", &cases);
}

#[test]
fn unused_allow_query_scope_check_json_snapshot() {
    let saved = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/unused-allow-query-scope/fixture");
    let cases: Vec<_> = [
        ("callee", "skipped", ".no-mistakes.yml"),
        ("function", "skipped", "functions.yml"),
        ("excluded-target", "skipped", "excluded-target.yml"),
        ("ignore", "skipped", "ignore.yml"),
        ("custom-skip", "skipped", "custom-skip.yml"),
        ("excluded-error", "excluded-error", ".no-mistakes.yml"),
    ]
    .into_iter()
    .map(|(label, folder, config)| {
        let root = saved.join(folder);
        (label, root.clone(), root.join(config))
    })
    .collect();
    assert_saved_fixture("unused_allow_query_scope", &cases);
}

#[test]
fn unused_allow_rule_override_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/unused-allow-rule-override/fixture");
    let baseline_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-correspondence/baseline");
    let mut cases: Vec<_> = [
        ("mixed-default", ".no-mistakes.yml"),
        ("advisory-severity", "advisory-severity-report-allow.yml"),
        ("repo-ignore-override", "repo-ignore-rule-report.yml"),
        ("repo-report-override", "repo-report-rule-overrides.yml"),
        ("forbidden-dependencies", "forbidden-dependencies.yml"),
    ]
    .into_iter()
    .map(|(label, config)| (label, root.clone(), root.join(config)))
    .collect();
    cases.push((
        "test-correspondence-baseline",
        baseline_root.clone(),
        baseline_root.join("policy-override.yml"),
    ));
    assert_saved_fixture("unused_allow_rule_override", &cases);
}

#[test]
fn unused_allow_rule_override_rejects_invalid_policy() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/unused-allow-rule-override/fixture");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(root.join("invalid-rule-policy.yml"))
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("unsupported")
            && stderr.contains("advise")
            && stderr.contains("report")
            && stderr.contains("ignore"),
        "{stderr}"
    );
}

#[test]
fn queue_allow_paths_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-audit");
    let cases = ["full.yml", "partial.yml"].map(|name| (name, root.clone(), root.join(name)));
    assert_saved_fixture("queue_allow_paths", &cases);
}

#[test]
fn queue_allow_paths_scoped_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-audit");
    super::check_json_snapshot::assert_saved_fixture_with_env_and_args(
        "queue_allow_paths_scoped",
        &[("skip", root.clone(), root.join("full.yml"))],
        &[],
        &["--skip", "test-no-retries"],
    );
}

#[test]
fn queue_allow_paths_invalid_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-audit");
    let cases =
        ["invalid.yml", "invalid-retention.yml"].map(|name| (name, root.clone(), root.join(name)));
    assert_saved_fixture("queue_allow_paths_invalid", &cases);
}

#[test]
fn queue_allow_paths_failed_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-failed");
    assert_saved_fixture(
        "queue_allow_paths_failed",
        &[("parse", root.clone(), root.join("failed.yml"))],
    );
}

#[test]
fn queue_allow_paths_unknown_defaults_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-unknown");
    assert_saved_fixture(
        "queue_allow_paths_unknown_defaults",
        &[("unknown", root.clone(), root.join("unknown.yml"))],
    );
}

#[test]
fn queue_allow_paths_imported_runtime_name_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-import");
    let bounded =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-bounded");
    let overrides = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/queue-allow-overrides");
    let removed =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check/queue-allow-removed");
    assert_saved_fixture(
        "queue_allow_paths_imported_runtime_name",
        &[
            ("runtime", root.clone(), root.join("import.yml")),
            ("bounded", bounded.clone(), bounded.join("bounded.yml")),
            (
                "overrides",
                overrides.clone(),
                overrides.join("overrides.yml"),
            ),
            ("removed", removed.clone(), removed.join("removed.yml")),
        ],
    );
}

#[test]
fn remaining_exception_options_check_json_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
    let mut cases = [
        "dependabot",
        "duplication",
        "fixture-size",
        "held-client",
        "materialized-view",
        "relative-imports",
    ]
    .into_iter()
    .flat_map(|fixture| {
        let root = rules_path("unused-rule-exceptions", "fixture", fixture);
        [
            (format!("{fixture}-full"), root.clone(), PathBuf::new()),
            (
                format!("{fixture}-partial"),
                root.clone(),
                root.join("partial.yml"),
            ),
        ]
    })
    .collect::<Vec<_>>();
    let root = rules_path("unused-rule-exceptions", "fixture", "relative-imports");
    cases.push((
        "relative-imports-uncertain".to_owned(),
        root.clone(),
        root.join("uncertain.yml"),
    ));
    let inputs = cases
        .iter()
        .map(|(name, root, config)| (name.as_str(), root.clone(), config.clone()))
        .collect::<Vec<_>>();
    let report = assert_saved_fixture_report("remaining_exception_options", &inputs, &[], &[]);
    for (name, _, _) in cases {
        let case = &report[&name];
        if name.ends_with("-partial") {
            assert_eq!(case["exitCode"], 0, "{name}: {case}");
            continue;
        }
        if name.ends_with("-uncertain") {
            assert_eq!(case["exitCode"], 1, "{name}: {case}");
            let findings = case["report"]["rules"].as_array().unwrap();
            assert_eq!(findings.len(), 1, "{name}: {case}");
            assert_eq!(findings[0]["rule"], "no-cross-package-relative-imports");
            continue;
        }
        assert_eq!(case["exitCode"], 1, "{name}: {case}");
        let rules = case["report"]["rules"].as_array().unwrap();
        assert_eq!(
            rules.len(),
            if name.starts_with("materialized-view") || name.starts_with("held-client") {
                2
            } else {
                1
            },
            "{name}: {case}"
        );
        assert!(
            rules
                .iter()
                .all(|finding| finding["rule"] == "unused-allow-entry"),
            "{name}: {case}"
        );
    }
}

#[test]
fn materialized_view_review_regressions_match_snapshot() {
    use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
    let root = rules_path(
        "unused-rule-exceptions",
        "fixture",
        "materialized-view-review",
    );
    let cases = ["uncertain", "scoped"].map(|name| (name, root.join(name), PathBuf::new()));
    let report =
        assert_saved_fixture_report("materialized_view_review_regressions", &cases, &[], &[]);

    let uncertain = report["uncertain"]["report"]["rules"].as_array().unwrap();
    assert_eq!(uncertain.len(), 1);
    assert_eq!(uncertain[0]["target"], "materialized-view:visible_totals");
    assert!(uncertain[0]["message"]
        .as_str()
        .unwrap()
        .contains("cannot analyze definition"));

    let scoped = report["scoped"]["report"]["rules"].as_array().unwrap();
    assert_eq!(scoped.len(), 2);
    assert!(scoped
        .iter()
        .all(|finding| finding["file"] == "migrations/003_current.sql"));
}

#[test]
fn project_exclusions_check_json_snapshot() {
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/check/project-exclusions");
    assert_saved_fixture("project_exclusions", &[("shared", root, PathBuf::new())]);
}
