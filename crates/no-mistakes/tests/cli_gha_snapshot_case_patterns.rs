//! Rules on the two shell command readers, over `case` statements: a
//! `fixture/case-patterns` holds a `bad.yml` and its `clean.yml` twin.

use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn github_actions_case_patterns_json_matches_snapshot() {
    let cases = [
        "run-command-policy",
        "download-integrity",
        "env-policy",
        "pr-diff-range",
        "no-poll-wait-job",
        "vitest-project-selection",
    ]
    .map(|rule| {
        let root = rules_path(
            &format!("github-actions-{rule}"),
            "fixture",
            "case-patterns",
        );
        let config = root.join(".no-mistakes.yml");
        (rule, root, config)
    });
    assert_saved_fixture("github_actions_case_patterns", &cases);
}
