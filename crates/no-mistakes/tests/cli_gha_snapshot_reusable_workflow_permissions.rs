use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "github-actions-reusable-workflow-permissions";

#[test]
fn reusable_workflow_permissions_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "main");
    assert_saved_fixture(
        "github_actions_reusable_workflow_permissions",
        &[
            (
                "report",
                root.clone(),
                rules_path(RULE, "configs", "default.yml"),
            ),
            ("advise", root, rules_path(RULE, "configs", "advise.yml")),
        ],
    );
}
