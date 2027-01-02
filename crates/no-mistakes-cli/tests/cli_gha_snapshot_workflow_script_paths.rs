use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "github-actions-workflow-script-paths";

#[test]
fn github_actions_workflow_script_paths_json_matches_snapshot() {
    let policy = rules_path(RULE, "configs", "policy.yml");
    let empty = rules_path(RULE, "configs", "empty.yml");
    let pr_only = rules_path(RULE, "configs", "pr-only.yml");
    let report = rules_path(RULE, "configs", "unanalyzable-report.yml");
    let ignore = rules_path(RULE, "configs", "unanalyzable-ignore.yml");
    assert_saved_fixture(
        "github_actions_workflow_script_paths",
        &[
            (
                "review-hardening",
                rules_path(RULE, "fixture", "review-hardening"),
                policy.clone(),
            ),
            (
                "bash-dirs-and-options",
                rules_path(RULE, "fixture", "bash-dirs-and-options"),
                policy.clone(),
            ),
            (
                "directory-edge-cases",
                rules_path(RULE, "fixture", "directory-edge-cases"),
                policy.clone(),
            ),
            (
                "shell-edge-coverage",
                rules_path(RULE, "fixture", "shell-edge-coverage"),
                rules_path(RULE, "configs", "shell-edge-coverage.yml"),
            ),
            (
                "reported",
                rules_path(RULE, "fixture", "reported"),
                policy.clone(),
            ),
            (
                "compliant",
                rules_path(RULE, "fixture", "compliant"),
                policy.clone(),
            ),
            ("pr-only", rules_path(RULE, "fixture", "reported"), pr_only),
            (
                "unanalyzable-advise",
                rules_path(RULE, "fixture", "unanalyzable"),
                policy,
            ),
            (
                "empty-opt-in",
                rules_path(RULE, "fixture", "reported"),
                empty,
            ),
            (
                "unanalyzable-report",
                rules_path(RULE, "fixture", "unanalyzable"),
                report,
            ),
            (
                "unanalyzable-ignore",
                rules_path(RULE, "fixture", "unanalyzable"),
                ignore,
            ),
        ],
    );
}

#[test]
fn github_actions_workflow_script_paths_cli_and_composites_matches_snapshot() {
    assert_saved_fixture(
        "github_actions_workflow_script_paths_cli_and_composites",
        &["cli-and-composites", "workspace-packages"].map(|fixture| {
            (
                fixture,
                rules_path(RULE, "fixture", fixture),
                rules_path(RULE, "configs", "policy.yml"),
            )
        }),
    );
}

#[test]
fn bun_build_applies_late_cwd_to_rules_and_workflow_edges() {
    let root = rules_path(RULE, "fixture", "bun-late-cwd");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "github_actions_workflow_script_paths_bun_late_cwd",
        &[
            ("root", root.clone(), root.join(".no-mistakes.yml")),
            ("app", root.clone(), root.join("app.yml")),
        ],
        &[],
        &[],
    );
    for (scope, expected) in [
        ("root", "scripts/control.ts"),
        ("app", "app/scripts/first.ts"),
    ] {
        let targets: Vec<_> = report[scope]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["target"] != "unanalyzable")
            .map(|finding| finding["target"].as_str().unwrap())
            .collect();
        assert_eq!(targets, [expected]);
    }

    let steps = |file: &str| {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "--lock-timeout",
                "0",
                "dependents",
                "--root",
                root.to_str().unwrap(),
                file,
                "--relationship",
                "workflow-run",
                "--format",
                "json",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let graph: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        graph["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|node| node["step"].as_u64())
            .collect::<Vec<_>>()
    };
    assert_eq!(steps("app/scripts/first.ts"), [0]);
    assert_eq!(steps("scripts/control.ts"), [2]);
    for file in [
        "scripts/first.ts",
        "scripts/unknown.ts",
        "app/scripts/unknown.ts",
    ] {
        assert!(steps(file).is_empty(), "{file}");
    }
}

#[test]
fn github_actions_workflow_script_paths_bun_matches_snapshot() {
    let policy = rules_path(RULE, "configs", "policy.yml");
    assert_saved_fixture(
        "github_actions_workflow_script_paths_bun",
        &[
            ("bun", rules_path(RULE, "fixture", "bun"), policy.clone()),
            (
                "bun-rewrites",
                rules_path(RULE, "fixture", "bun-rewrites"),
                policy.clone(),
            ),
            (
                "bun-rewrites-uncovered",
                rules_path(RULE, "fixture", "bun-rewrites-uncovered"),
                policy,
            ),
        ],
    );
}

#[test]
fn bun_build_excludes_redirects_and_background_commands() {
    let root = rules_path(RULE, "fixture", "bun-build-shell");
    for (file, expected) in [
        ("scripts/first.ts", vec![0, 1]),
        ("scripts/second.ts", vec![1]),
        ("scripts/output.ts", vec![]),
        ("scripts/background.ts", vec![]),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
            .args([
                "--lock-timeout",
                "0",
                "dependents",
                "--root",
                root.to_str().unwrap(),
                file,
                "--relationship",
                "workflow-run",
                "--format",
                "json",
            ])
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        let graph: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let steps: Vec<_> = graph["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|node| node["step"].as_u64())
            .collect();
        assert_eq!(steps, expected, "{file}");
    }
}

#[test]
fn bun_build_checks_each_entrypoint_against_the_push_filter() {
    let cases = ["bun-build", "bun-build-partial"].map(|name| {
        let root = rules_path(RULE, "fixture", name);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    });
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "github_actions_workflow_script_paths_bun_build",
        &cases,
        &[],
        &[],
    );
    let targets = |name: &str| {
        report[name]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["target"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        targets("bun-build"),
        ["scripts/first.ts", "scripts/second.ts"]
    );
    assert_eq!(targets("bun-build-partial"), ["scripts/second.ts"]);
}

#[test]
fn bun_build_options_respect_workspace_and_directory_scope() {
    let root = rules_path(RULE, "fixture", "bun-build-options");
    let config = rules_path(RULE, "configs", "bun-build-options.yml");
    assert_saved_fixture(
        "github_actions_workflow_script_paths_bun_build_options",
        &[("bun-build-options", root, config)],
    );
}

#[test]
fn bun_build_compile_options_check_entrypoints_and_workflow_dependents() {
    let root = rules_path(RULE, "fixture", "bun-build-compile");
    let config = root.join(".no-mistakes.yml");
    let report = super::check_json_snapshot::assert_saved_fixture_report(
        "github_actions_workflow_script_paths_bun_build_compile",
        &[("bun-build-compile", root.clone(), config)],
        &[],
        &[],
    );
    let targets: Vec<_> = report["bun-build-compile"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["target"].as_str().unwrap())
        .collect();
    assert_eq!(
        targets,
        [
            "scripts/fourth.ts",
            "scripts/first.ts",
            "scripts/second.ts",
            "scripts/first.ts",
            "scripts/third.ts",
        ]
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args([
            "--lock-timeout",
            "0",
            "dependents",
            "scripts/second.ts",
            "--root",
            root.to_str().unwrap(),
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
    let deps: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let files: Vec<_> = deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|file| file["path"].as_str())
        .collect();
    assert_eq!(files, [".github/workflows/compile.yml"]);
}
