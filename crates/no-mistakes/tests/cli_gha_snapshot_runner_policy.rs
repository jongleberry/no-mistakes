use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "github-actions-runner-policy";

#[test]
fn runner_policy_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "main");
    assert_saved_fixture(
        "github_actions_runner_policy",
        &[
            (
                "report",
                root.clone(),
                rules_path(RULE, "configs", "default.yml"),
            ),
            ("advise", root, rules_path(RULE, "configs", "advise.yml")),
            (
                "matrix_merge_advisory",
                rules_path(RULE, "fixture", "matrix-merge"),
                rules_path(RULE, "configs", "matrix-merge.yml"),
            ),
            (
                "partial_matrix_exclusion",
                rules_path(RULE, "fixture", "matrix"),
                rules_path(RULE, "configs", "matrix-merge.yml"),
            ),
            (
                "workflow_shape_advisories",
                rules_path(RULE, "fixture", "scan-edges"),
                rules_path(RULE, "configs", "workflow-shapes.yml"),
            ),
            (
                "workflow_matrix_scalars",
                rules_path(RULE, "fixture", "matrix-scalars"),
                rules_path(RULE, "configs", "matrix-scalars.yml"),
            ),
            (
                "fully_excluded_required_job",
                rules_path(RULE, "fixture", "matrix-required"),
                rules_path(RULE, "configs", "matrix-required.yml"),
            ),
        ],
    );
}
