use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "github-actions-consistent-action-pins";

#[test]
fn github_actions_consistent_action_pins_json_matches_snapshot() {
    let aliases = rules_path(RULE, "fixture", "aliases");
    let fail = rules_path(RULE, "fixture", "fail");
    let pass = rules_path(RULE, "fixture", "pass");
    let suppression = rules_path(RULE, "fixture", "suppression");
    let suppressed_higher_split = rules_path(RULE, "fixture", "suppressed-higher-split");
    let unresolved = rules_path(RULE, "fixture", "unresolved");
    let cases = [
        ("aliases", aliases.clone(), aliases.join(".no-mistakes.yml")),
        ("fail", fail.clone(), fail.join(".no-mistakes.yml")),
        (
            "exclude-paths",
            fail,
            rules_path(RULE, "configs", "exclude.yml"),
        ),
        ("pass", pass.clone(), pass.join(".no-mistakes.yml")),
        (
            "suppression",
            suppression.clone(),
            suppression.join(".no-mistakes.yml"),
        ),
        (
            "suppressed-higher-split",
            suppressed_higher_split.clone(),
            suppressed_higher_split.join(".no-mistakes.yml"),
        ),
        (
            "unresolved-report",
            unresolved.clone(),
            unresolved.join(".no-mistakes.yml"),
        ),
        (
            "unresolved-advise",
            unresolved.clone(),
            rules_path(RULE, "configs", "advise.yml"),
        ),
        (
            "unresolved-ignore",
            unresolved,
            rules_path(RULE, "configs", "ignore.yml"),
        ),
    ];
    assert_saved_fixture("github_actions_consistent_action_pins", &cases);
}
