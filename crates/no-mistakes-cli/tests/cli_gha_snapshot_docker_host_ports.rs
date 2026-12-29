use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "github-actions-docker-host-ports";

#[test]
fn github_actions_docker_host_ports_json_matches_snapshot() {
    assert_saved_fixture(
        "github_actions_docker_host_ports",
        &[
            (
                "wrappers-variables",
                rules_path(RULE, "fixture", "3304-wrappers"),
                rules_path(RULE, "fixture/3304-wrappers", ".no-mistakes.yml"),
            ),
            (
                "pass",
                rules_path(RULE, "fixture", "pass"),
                rules_path(RULE, "configs", "pass.yml"),
            ),
            (
                "abstain",
                rules_path(RULE, "fixture", "abstain"),
                rules_path(RULE, "configs", "abstain.yml"),
            ),
            (
                "fail",
                rules_path(RULE, "fixture", "fail"),
                rules_path(RULE, "configs", "fail.yml"),
            ),
            (
                "suppressions",
                rules_path(RULE, "fixture", "suppressions"),
                rules_path(RULE, "configs", "fail.yml"),
            ),
            (
                "redirects",
                rules_path(RULE, "fixture", "redirects"),
                rules_path(RULE, "configs", "fail.yml"),
            ),
            (
                "option-values",
                rules_path(RULE, "fixture", "option-values"),
                rules_path(RULE, "configs", "fail.yml"),
            ),
            (
                "option-values-clean",
                rules_path(RULE, "fixture", "option-values-clean"),
                rules_path(RULE, "configs", "pass.yml"),
            ),
            (
                "redirects-clean",
                rules_path(RULE, "fixture", "redirects-clean"),
                rules_path(RULE, "configs", "pass.yml"),
            ),
            (
                "flow",
                rules_path(RULE, "fixture", "flow"),
                rules_path(RULE, "configs", "flow.yml"),
            ),
            (
                "array-append",
                rules_path(RULE, "fixture", "array-append"),
                rules_path(RULE, "configs", "workspace-user.yml"),
            ),
            (
                "workspace-user",
                rules_path(RULE, "fixture", "workspace-user"),
                rules_path(RULE, "configs", "workspace-user.yml"),
            ),
            (
                "workspace-mount-source",
                rules_path(RULE, "fixture", "workspace-mount-source"),
                rules_path(RULE, "configs", "workspace-user.yml"),
            ),
            (
                "wrappers",
                rules_path(RULE, "fixture", "wrappers"),
                rules_path(RULE, "fixture/wrappers", ".no-mistakes.yml"),
            ),
            (
                "wrappers-clean",
                rules_path(RULE, "fixture", "wrappers-clean"),
                rules_path(RULE, "fixture/wrappers-clean", ".no-mistakes.yml"),
            ),
        ],
    );
}

#[test]
fn matrix_shell_and_locations_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "matrix");
    assert_saved_fixture(
        "github_actions_matrix_shell_and_locations",
        &[
            (
                "redirect",
                rules_path(RULE, "fixture", "matrix-redirect"),
                root.join(".no-mistakes.yml"),
            ),
            ("defaults", root.clone(), root.join(".no-mistakes.yml")),
            ("workspace", root.clone(), root.join("workspace.yml")),
        ],
    );
}
