use super::check_json_snapshot::{assert_saved_fixture, rules_path};
use std::path::{Path, PathBuf};
use std::process::Command;

const RULE: &str = "github-actions-run-command-policy";

#[test]
fn repeated_commands_before_blank_line_keep_distinct_locations() {
    let root = rules_path(RULE, "fixture", "repeated-commands");
    let policy = rules_path(RULE, "configs", "policy.yml");
    assert_saved_fixture(
        "github_actions_repeated_commands",
        &[("trailing-blank", root, policy)],
    );
}

#[test]
fn matrix_command_variants_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "matrix");
    let defaults = rules_path(RULE, "fixture", "matrix-default");
    assert_saved_fixture(
        "github_actions_matrix_commands",
        &[
            ("variants", root.clone(), root.join(".no-mistakes.yml")),
            (
                "defaults",
                defaults.clone(),
                defaults.join(".no-mistakes.yml"),
            ),
        ],
    );
}

#[test]
fn github_actions_run_command_policy_json_matches_snapshot() {
    let bash = rules_path(RULE, "fixture", "bash-operands");
    let expansions = rules_path(RULE, "fixture", "argument-expansions");
    let policy = rules_path(RULE, "configs", "policy.yml");
    let policy_shell = rules_path(RULE, "configs", "policy-shell.yml");
    let empty = rules_path(RULE, "configs", "empty.yml");
    let report = rules_path(RULE, "configs", "unanalyzable-report.yml");
    let ignore = rules_path(RULE, "configs", "unanalyzable-ignore.yml");
    assert_saved_fixture(
        "github_actions_run_command_policy",
        &[
            (
                "bash-expressions",
                rules_path(RULE, "fixture", "bash-expressions"),
                bash.join(".no-mistakes.yml"),
            ),
            ("bash-operands", bash.clone(), bash.join(".no-mistakes.yml")),
            (
                "argument-expansions",
                expansions.clone(),
                expansions.join(".no-mistakes.yml"),
            ),
            (
                "reported",
                rules_path(RULE, "fixture", "reported"),
                policy.clone(),
            ),
            (
                "disabled-file",
                rules_path(RULE, "fixture", "suppressions"),
                policy.clone(),
            ),
            (
                "compliant",
                rules_path(RULE, "fixture", "compliant"),
                policy.clone(),
            ),
            (
                "unparsable",
                rules_path(RULE, "fixture", "unparsable"),
                policy,
            ),
            (
                "shell-scripts",
                rules_path(RULE, "fixture", "shell-scripts"),
                policy_shell,
            ),
            (
                "empty-opt-in",
                rules_path(RULE, "fixture", "reported"),
                empty,
            ),
            (
                "unparsable-report",
                rules_path(RULE, "fixture", "unparsable"),
                report,
            ),
            (
                "unparsable-ignore",
                rules_path(RULE, "fixture", "unparsable"),
                ignore,
            ),
            (
                "require-env",
                rules_path(RULE, "fixture", "require-env"),
                rules_path(RULE, "configs", "require-env.yml"),
            ),
            (
                "require-env-detached",
                rules_path(RULE, "fixture", "require-env-detached"),
                rules_path(RULE, "configs", "require-env.yml"),
            ),
        ],
    );
}

#[test]
fn github_actions_run_command_policy_require_wrapper_json_matches_snapshot() {
    let issue = rules_path(RULE, "fixture", "require-wrapper-issue");
    let cases = rules_path(RULE, "fixture", "require-wrapper");
    let scope = rules_path(RULE, "fixture", "require-wrapper-scope");
    let except = rules_path(RULE, "fixture", "require-wrapper-except");
    let config = |name: &str| rules_path(RULE, "configs", &format!("require-wrapper-{name}.yml"));
    assert_saved_fixture(
        "github_actions_run_command_policy_require_wrapper",
        &[
            (
                "issue-commands-only",
                issue.clone(),
                issue.join(".no-mistakes.yml"),
            ),
            ("issue-require-wrapper", issue.clone(), config("issue")),
            ("issue-combined", issue, config("combined")),
            ("cases", cases.clone(), cases.join(".no-mistakes.yml")),
            (
                "except-launchers",
                except.clone(),
                except.join(".no-mistakes.yml"),
            ),
            ("include", scope.clone(), config("include")),
            ("shell-files", scope.clone(), config("shell-files")),
            ("exclude", scope.clone(), config("exclude")),
            ("project", scope, config("project")),
        ],
    );
}

#[test]
fn github_actions_run_command_policy_wrapper_except_json_matches_snapshot() {
    let own = |name: &str| {
        let root = rules_path(RULE, "fixture", name);
        (root.clone(), root.join(".no-mistakes.yml"))
    };
    let (gaps, gaps_config) = own("require-wrapper-gaps");
    let (paths, paths_config) = own("require-wrapper-variable-path");
    let (workspace, workspace_config) = own("require-wrapper-workspace-script");
    assert_saved_fixture(
        "github_actions_run_command_policy_wrapper_except",
        &[
            ("issue", gaps, gaps_config),
            ("variable-path", paths, paths_config),
            ("workspace-script", workspace, workspace_config),
        ],
    );
}

#[test]
fn github_actions_run_command_policy_wrapper_max_per_step_json_matches_snapshot() {
    let fixture = |name: &str| rules_path(RULE, "fixture", name);
    let config = |name: &str| rules_path(RULE, "configs", &format!("require-wrapper-{name}.yml"));
    let steps = fixture("require-wrapper-max-per-step");
    let own = steps.join(".no-mistakes.yml");
    assert_saved_fixture(
        "github_actions_run_command_policy_wrapper_max_per_step",
        &[
            ("issue", fixture("require-wrapper-gaps"), config("max-one")),
            ("one", steps.clone(), own),
            ("two", steps, config("max-two")),
        ],
    );
}

#[test]
fn github_actions_run_command_policy_wrapper_commands_json_matches_snapshot() {
    let fixture = |name: &str| rules_path(RULE, "fixture", name);
    let own = |name: &str| (fixture(name), fixture(name).join(".no-mistakes.yml"));
    let config = |name: &str| rules_path(RULE, "configs", &format!("wrapper-commands-{name}.yml"));
    let (cases, cases_config) = own("wrapper-commands");
    let (custom, custom_config) = own("wrapper-commands-custom");
    let (sudo, sudo_config) = own("wrapper-commands-sudo");
    let scope = fixture("wrapper-commands-scope");
    assert_saved_fixture(
        "github_actions_run_command_policy_wrapper_commands",
        &[
            ("cases", cases, cases_config),
            ("custom-wrapper", custom, custom_config),
            ("launcher-wrapper", sudo, sudo_config),
            ("include", scope.clone(), config("include")),
            ("shell-files", scope.clone(), config("shell-files")),
            ("exclude", scope.clone(), config("exclude")),
            ("project", scope, config("project")),
        ],
    );
}

#[test]
fn github_actions_run_command_policy_invalid_options_fail_early_with_exit_2() {
    let root = rules_path(RULE, "fixture", "shell-scripts");
    let config = rules_path(RULE, "configs", "invalid-shell-glob.yml");
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["--lock-timeout", "0", "--jobs", "1", "check", "--root"])
        .arg(&root)
        .arg("--config")
        .arg(&config)
        .args(["--format", "json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty(), "stdout must be empty on exit 2");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("options.shellFiles"), "{stderr}");
}

#[test]
fn github_actions_run_command_policy_analysis_boundaries_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "analysis-boundaries");
    assert_saved_fixture(
        "github_actions_run_command_policy_analysis_boundaries",
        &analysis_boundary_cases(&root),
    );
}

#[cfg(unix)]
#[test]
fn github_actions_run_command_policy_unreadable_json_matches_snapshot() {
    let fixture =
        super::saved_fixture::materialize_path(&rules_path(RULE, "fixture", "source-failure"));
    let root = fixture.path();
    let workflow = ".github/workflows/unavailable.yml";
    for args in [
        &["init", "--quiet"][..],
        &["add", "--force", "--", ".github/workflows"],
    ] {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    // The index still describes a regular file after the worktree replacement.
    std::fs::rename(root.join("unavailable-workflow.link"), root.join(workflow)).unwrap();

    assert_saved_fixture(
        "github_actions_run_command_policy_unreadable",
        &analysis_boundary_cases(root),
    );
}

fn analysis_boundary_cases(root: &Path) -> [(&'static str, PathBuf, PathBuf); 3] {
    ["advise", "report", "ignore"].map(|mode| {
        (
            mode,
            root.to_path_buf(),
            rules_path(RULE, "configs", &format!("analysis-boundaries-{mode}.yml")),
        )
    })
}

#[test]
fn github_actions_run_command_policy_nested_commands_match_snapshot() {
    let policy = rules_path(RULE, "configs", "policy.yml");
    assert_saved_fixture(
        "github_actions_run_command_policy_nested_commands",
        &[
            (
                "nested",
                rules_path(RULE, "fixture", "nested-commands"),
                policy.clone(),
            ),
            (
                "clean",
                rules_path(RULE, "fixture", "nested-commands-clean"),
                policy,
            ),
        ],
    );
}
