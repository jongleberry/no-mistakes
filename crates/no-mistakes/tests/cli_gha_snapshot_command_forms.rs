//! Every rule on the shared shell command reader, over the same ways to write a
//! command: `fixture/command-forms` holds a `bad.yml` and its `clean.yml` twin.

use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn github_actions_command_forms_json_matches_snapshot() {
    let cases = [
        "run-command-policy",
        "download-integrity",
        "no-insta-snapshot-updates",
        "env-policy",
        "workflow-script-paths",
        "pr-diff-range",
    ]
    .map(|rule| {
        let root = rules_path(
            &format!("github-actions-{rule}"),
            "fixture",
            "command-forms",
        );
        let config = root.join(".no-mistakes.yml");
        (rule, root, config)
    });
    assert_saved_fixture("github_actions_command_forms", &cases);
}
