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
