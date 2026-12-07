use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "github-actions-secret-allowlist";

#[test]
fn github_actions_secret_allowlist_json_matches_snapshot() {
    let policy = rules_path(RULE, "configs", "policy.yml");
    let empty = rules_path(RULE, "configs", "empty.yml");
    let fail = rules_path(RULE, "fixture", "fail");
    let pass = rules_path(RULE, "fixture", "pass");
    let suppression = rules_path(RULE, "fixture", "suppression");
    let unresolved = rules_path(RULE, "fixture", "unresolved");
    let cases = [
        ("fail", fail.clone(), policy.clone()),
        ("empty-options", fail, empty),
        ("pass", pass.clone(), pass.join(".no-mistakes.yml")),
        (
            "suppression",
            suppression.clone(),
            suppression.join(".no-mistakes.yml"),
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
    assert_saved_fixture("github_actions_secret_allowlist", &cases);
}
