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

/// A less usual spelling of a command or a step's shell gives the finding of
/// the usual one, which each `bad.yml` holds as `usual-spelling`.
#[test]
fn github_actions_command_spellings_json_matches_snapshot() {
    let cases = [
        (
            "escaped-separator",
            "github-actions-run-command-policy",
            "escaped-separator",
        ),
        (
            "run-command-policy-env-shell",
            "github-actions-run-command-policy",
            "env-shell",
        ),
        (
            "download-integrity-env-shell",
            "github-actions-download-integrity",
            "env-shell",
        ),
    ]
    .map(|(name, rule, fixture)| {
        let root = rules_path(rule, "fixture", fixture);
        let config = root.join(".no-mistakes.yml");
        (name, root, config)
    });
    assert_saved_fixture("github_actions_command_spellings", &cases);
}
