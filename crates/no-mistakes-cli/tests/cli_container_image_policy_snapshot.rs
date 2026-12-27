use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "container-image-policy";

#[test]
fn container_image_policy_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "main");
    assert_saved_fixture(
        "container_image_policy",
        &[
            (
                "report",
                root.clone(),
                rules_path(RULE, "configs", "default.yml"),
            ),
            ("advise", root, rules_path(RULE, "configs", "advise.yml")),
            (
                "continuations",
                rules_path(RULE, "fixture", "continuations"),
                rules_path(RULE, "configs", "advise.yml"),
            ),
            (
                "workflows",
                rules_path(RULE, "fixture", "workflows"),
                rules_path(RULE, "configs", "advise.yml"),
            ),
            (
                "action_images",
                rules_path(RULE, "fixture", "action-images"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "action_images_clean",
                rules_path(RULE, "fixture", "action-images-clean"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "buildx_rootless",
                rules_path(RULE, "fixture", "buildx-rootless"),
                rules_path(RULE, "fixture", "buildx-rootless").join("evidence-config.yml"),
            ),
            (
                "buildx_rootless_clean",
                rules_path(RULE, "fixture", "buildx-rootless-clean"),
                rules_path(RULE, "fixture", "buildx-rootless-clean").join("evidence-config.yml"),
            ),
            (
                "run_step_images",
                rules_path(RULE, "fixture", "run-step-images"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "run_step_images_clean",
                rules_path(RULE, "fixture", "run-step-images-clean"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "launcher_matrix",
                rules_path(RULE, "fixture", "launcher-matrix"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "launcher_matrix_clean",
                rules_path(RULE, "fixture", "launcher-matrix-clean"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "github_env_daemon",
                rules_path(RULE, "fixture", "github-env-daemon"),
                rules_path(RULE, "fixture", "github-env-daemon").join("evidence-config.yml"),
            ),
            (
                "github_env_daemon_clean",
                rules_path(RULE, "fixture", "github-env-daemon-clean"),
                rules_path(RULE, "fixture", "github-env-daemon-clean").join("evidence-config.yml"),
            ),
            (
                "shell_entrypoint",
                rules_path(RULE, "fixture", "shell-entrypoint"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "shell_entrypoint_clean",
                rules_path(RULE, "fixture", "shell-entrypoint-clean"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "shell_option_state",
                rules_path(RULE, "fixture", "shell-option-state"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "shell_option_state_clean",
                rules_path(RULE, "fixture", "shell-option-state-clean"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "dockerignore_companion",
                rules_path(RULE, "fixture", "dockerignore-companion"),
                rules_path(RULE, "configs", "default.yml"),
            ),
            (
                "shell_test",
                rules_path(RULE, "fixture", "shell-test"),
                rules_path(RULE, "fixture", "shell-test").join(".no-mistakes.yml"),
            ),
        ],
    );
}
