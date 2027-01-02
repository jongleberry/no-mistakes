use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/config-v2/strict-root-project/fixture")
}

fn check(root: &Path, config: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
    command.args(["--jobs", "1", "check", "--format", "json", "--root"]);
    command.arg(root);
    if let Some(config) = config {
        command.args(["--config", config]);
    }
    command.output().unwrap()
}

fn rejected_config(root: &Path, config: &str) -> String {
    let out = check(root, Some(config));
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{config}: {stderr}");
    assert!(
        out.stdout.is_empty(),
        "{config}: published a partial report"
    );
    assert!(stderr.contains(config), "{stderr}");
    stderr
}

#[test]
fn invalid_root_and_project_configurations_exit_two_before_analysis() {
    let root = fixture();
    let cases = [
        (
            "4422.yml",
            "rules[0].projects[0]: undeclared project `missing`",
        ),
        ("4423.yml", "projects.example.routes[0]"),
        ("4426.yml", "projects.example.queues.waitScopes[0]"),
        ("4431.yml", "incldue"),
        ("4432.yml", "workflowsDirs"),
        ("4434.yml", "checks.commands[0].include[0]"),
        ("4437.yml", "checks.commands[0].exclude[0]"),
        ("4442.yml", "4442.yml:3:"),
        ("4442.json", "4442.json:2:"),
        ("4443.yml", "rules[0].include[0]"),
        ("4444.yml", "projects.example.root"),
        ("4446.yml", "queues.requiredJobOptions[0]"),
        ("4447.yml", "skipDirectory"),
        ("4448.yml", "incldue"),
        ("4449.yml", "enqueue"),
        ("4451.yml", "routerFields"),
        ("4452.yml", "destinaton"),
        ("4453.yml", "vitset"),
        ("4454.yml", "factory"),
        ("4455.yml", "functons"),
        ("4477.json", "configuration root must be a mapping"),
        ("4477-nested.jsonc", "ci:"),
        ("4478.yml", "projects.example.postgres.unanalyzableSql"),
        ("4482.yml", "projects.example.trpc.routers[0]"),
        ("null-rules.json", "rules:"),
        ("null-projects.jsonc", "projects:"),
        ("null-project-routes.yml", "projects.example.routes:"),
        ("null-project-routes.json", "projects.example.routes:"),
    ];
    for (config, expected) in cases {
        let stderr = rejected_config(&root, config);
        assert!(stderr.contains(expected), "{stderr}");
    }

    for config in ["4477-null.json", "4477-null.yml"] {
        rejected_config(&root, config);
    }

    for name in [
        "valid.yml",
        "empty.yml",
        "empty-containers.yml",
        "legacy-sql-policies.yml",
    ] {
        let valid = check(&root, Some(name));
        assert_eq!(valid.status.code(), Some(0), "{name}: {:?}", valid.stderr);
        assert!(serde_json::from_slice::<serde_json::Value>(&valid.stdout).is_ok());
    }
}

#[test]
fn legacy_guardrails_configs_exit_two_before_analysis() {
    let base = fixture()
        .join("../../legacy-guardrails/fixture")
        .canonicalize()
        .unwrap();
    for (directory, file) in [
        ("yaml", ".guardrailsrc.yaml"),
        ("yml", ".guardrailsrc.yml"),
        ("json", ".guardrailsrc.json"),
        ("jsonc", ".guardrailsrc.jsonc"),
    ] {
        let out = check(&base.join(directory), None);
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(2), "{directory}: {stderr}");
        assert!(
            out.stdout.is_empty(),
            "{directory}: printed a partial report"
        );
        assert!(stderr.contains(file), "{directory}: {stderr}");
        assert!(stderr.contains("no longer read"), "{directory}: {stderr}");
        assert!(
            stderr.contains("move its settings to .no-mistakes.yml"),
            "{directory}: {stderr}"
        );
    }

    let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1", "react", "check", "--root"])
        .arg(base.join("yaml"))
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "react check: {stderr}");
    assert!(out.stdout.is_empty(), "react check printed a report");
    assert!(
        stderr.contains(".guardrailsrc.yaml"),
        "react check: {stderr}"
    );
    assert!(stderr.contains("no longer read"), "react check: {stderr}");
}

#[test]
fn legacy_guardrails_explicit_config_and_config_reading_queries_exit_two() {
    let base = fixture()
        .join("../../legacy-guardrails/fixture")
        .canonicalize()
        .unwrap();
    let explicit = base.join("explicit");
    for config in [".guardrailsrc.yml", "guardrailsrc.yml"] {
        let out = check(&explicit, Some(config));
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(2), "{config}: {stderr}");
        assert!(stderr.contains(config), "{config}: {stderr}");
        assert!(stderr.contains("no longer read"), "{config}: {stderr}");
    }

    for args in [
        vec!["react", "analyze"],
        vec!["react", "check"],
        vec!["react", "usages", "src/component.tsx"],
    ] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command
            .args(["--jobs", "1"])
            .args(&args)
            .args(["--config", "guardrailsrc.yml", "--root"])
            .arg(&explicit);
        let out = command.output().unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        let name = args.join(" ");
        assert_eq!(out.status.code(), Some(2), "{name}: {stderr}");
        assert!(out.stdout.is_empty(), "{name}: printed a partial report");
        assert!(stderr.contains("guardrailsrc.yml"), "{name}: {stderr}");
        assert!(stderr.contains("no longer read"), "{name}: {stderr}");
    }

    let query = base.join("query");
    let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--jobs",
            "1",
            "dependents",
            "src/b.ts",
            "--format",
            "json",
            "--root",
        ])
        .arg(&query)
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(out.stdout.is_empty(), "printed a partial report");
    assert!(stderr.contains(".guardrailsrc.yml"), "{stderr}");
}

#[test]
fn config_loading_command_families_exit_two_for_a_legacy_only_project() {
    let root = fixture()
        .join("../../legacy-guardrails/fixture/query")
        .canonicalize()
        .unwrap();
    let cases: &[&[&str]] = &[
        &["postgres", "lock-inventory"],
        &["dependencies", "src/a.ts"],
        &["dependents", "src/b.ts"],
        &["symbols", "src/a.ts"],
        &["import-usages", "src/a.ts"],
        &["importers", "src/b.ts"],
        &["exports-of", "src/b.ts"],
        &["dead-exports", "src/b.ts"],
        &["call-sites", "src/b.ts", "value"],
        &[
            "static-call-properties",
            "--callee",
            "register",
            "--property",
            "key",
            "src/registry.ts",
        ],
        &["string-literals", "src/a.ts"],
        &["sql-relations", "--import-specifier", "sql", "src/a.ts"],
        &["resolve-check", "src/a.ts"],
        &["fetches"],
        &["flow", "src/a.ts"],
        &["playwright", "check"],
        &["react", "analyze"],
        &["react", "check"],
        &["react", "usages", "src/component.tsx"],
        &["queues", "check"],
        &["server", "routes"],
        &["infra", "resource-refs", "null_resource.probe"],
        &["dynamodb", "analyze"],
        &["swift", "importers", "src/player.swift"],
        &["check"],
        &["config", "resolve"],
        &["tests", "plan", "jest", "--changed-file", "src/a.ts"],
        &["ci", "impact", "src/a.ts"],
        &["impacted-checks", "src/a.ts"],
        &["data-pw", "legacy-probe"],
        &["effects", "example", "--entry", "src/a.ts"],
        &["rsc-callers", "src/component.tsx"],
        &["registry-extension", "src/registry.ts"],
    ];
    for args in cases {
        let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command
            .args(["--jobs", "1"])
            .args(*args)
            .arg("--root")
            .arg(&root);
        let out = command.output().unwrap();
        let stderr = String::from_utf8(out.stderr).unwrap();
        let name = args.join(" ");
        assert_eq!(out.status.code(), Some(2), "{name}: {stderr}");
        assert!(out.stdout.is_empty(), "{name}: printed a partial report");
        assert!(stderr.contains(".guardrailsrc.yml"), "{name}: {stderr}");
        assert!(stderr.contains("no longer read"), "{name}: {stderr}");
    }

    let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--jobs", "1", "changes", "diff", "--base-root"])
        .arg(&root)
        .arg("--head-root")
        .arg(&root)
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "changes diff: {stderr}");
    assert!(
        out.stdout.is_empty(),
        "changes diff printed a partial report"
    );
    assert!(
        stderr.contains(".guardrailsrc.yml"),
        "changes diff: {stderr}"
    );
}

#[test]
fn modern_config_takes_precedence_and_config_free_commands_ignore_legacy_files() {
    let base = fixture()
        .join("../../legacy-guardrails/fixture")
        .canonicalize()
        .unwrap();
    let modern = check(&base.join("modern"), None);
    assert_eq!(
        modern.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&modern.stderr)
    );
    assert!(serde_json::from_slice::<serde_json::Value>(&modern.stdout).is_ok());

    let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .current_dir(base.join("yaml"))
        .args(["skill", "no-mistakes"])
        .output()
        .unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn config_fragments_count_as_modern_configuration_when_a_legacy_file_remains() {
    let root = fixture()
        .join("../../legacy-guardrails/fixture/fragments")
        .canonicalize()
        .unwrap();
    let cases: &[&[&str]] = &[
        &["check", "--format", "json"],
        &["config", "resolve"],
        &["dependents", "src/b.ts", "--format", "json"],
        &["react", "analyze"],
        &["react", "check"],
        &["react", "usages", "src/component.tsx"],
    ];
    for args in cases {
        let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
        command
            .args(["--jobs", "1"])
            .args(*args)
            .arg("--root")
            .arg(&root);
        let out = command.output().unwrap();
        let name = args.join(" ");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

#[test]
fn empty_or_baseline_only_config_directories_still_reject_a_legacy_file() {
    let base = fixture()
        .join("../../legacy-guardrails/fixture")
        .canonicalize()
        .unwrap();
    for directory in ["empty-config-dir", "baseline-only"] {
        let root = base.join(directory);
        for args in [
            vec!["check", "--format", "json"],
            vec!["config", "resolve"],
            vec!["react", "check"],
        ] {
            let mut command = Command::new(env!("CARGO_BIN_EXE_no-mistakes"));
            command
                .args(["--jobs", "1"])
                .args(&args)
                .arg("--root")
                .arg(&root);
            let out = command.output().unwrap();
            let stderr = String::from_utf8(out.stderr).unwrap();
            let name = args.join(" ");
            assert_eq!(out.status.code(), Some(2), "{directory} {name}: {stderr}");
            assert!(
                out.stdout.is_empty(),
                "{directory} {name}: printed a partial report"
            );
            assert!(
                stderr.contains(".guardrailsrc.yml"),
                "{directory} {name}: {stderr}"
            );
            assert!(
                stderr.contains("no longer read"),
                "{directory} {name}: {stderr}"
            );
        }
    }
}

#[test]
fn inherited_annotation_policy_uses_normalized_project_value() {
    let root = fixture().join("../../../codebase-analysis/rule-analysis-policy/fixture");
    let output = check(&root, Some("project-annotation-ignore.yml"));
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["rules"], serde_json::json!([]));
    assert!(report["incomplete"].is_null(), "{report}");
}

#[test]
fn inherited_project_report_overrides_repository_ignore() {
    let root = fixture().join("../../../codebase-analysis/rule-analysis-policy/fixture");
    let output = check(&root, Some("project-report-override.yml"));
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["incomplete"].is_null(), "{report}");
    let findings: Vec<_> = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(no_mistakes_core::test_support::check_rule_ids)
        .collect();
    assert_eq!(
        findings,
        ["postgres-no-offset", "postgres-require-query-annotation"]
    );
}

#[test]
fn strict_config_reports_the_unknown_fragment_key_on_its_own_line() {
    let root = fixture().join("fragment").canonicalize().unwrap();
    let out = check(&root, None);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8(out.stderr).unwrap().replace('\\', "/");
    let stderr = stderr.replace(&root.to_string_lossy().replace('\\', "/"), "<root>");
    assert!(stderr.contains("projects/example.yml:3:"), "{stderr}");
    insta::assert_snapshot!("unknown_project_fragment_key", stderr.trim());
}

#[test]
fn server_routes_exits_two_for_invalid_discovered_config() {
    let root = fixture().join("../../../server-ast-routes/malformed-config/fixture");
    let out = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--jobs", "1", "server", "routes", "--format", "json", "--root",
        ])
        .arg(root)
        .output()
        .unwrap();
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(out.stdout.is_empty());
    assert!(stderr.contains(".no-mistakes.yml"), "{stderr}");
}

#[test]
fn invalid_rule_scopes_and_yaml_merge_helpers_fail_before_rule_execution() {
    let rule_fixtures = fixture().join("../../../rules");
    for (rule, root, config, field) in [
        (
            "require-storybook-stories",
            "missing",
            "unknown-project.yml",
            "rules[0].projects[0]",
        ),
        (
            "require-storybook-stories",
            "comments",
            "missing-project.yml",
            "rules[0].projects[0]",
        ),
        (
            "no-mistakes-config",
            "merge-key",
            "merge-key.yml",
            "unknown field `shared`",
        ),
    ] {
        let root = rule_fixtures.join(rule).join("fixture").join(root);
        let out = check(&root, Some(&format!("../../configs/{config}")));
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(2), "{stderr}");
        assert!(
            out.stdout.is_empty(),
            "{config}: published a partial report"
        );
        assert!(stderr.contains(field), "{stderr}");
    }
}
