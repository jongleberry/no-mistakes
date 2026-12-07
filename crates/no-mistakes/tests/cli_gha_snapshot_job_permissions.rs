use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "github-actions-job-permissions";

#[test]
fn github_actions_job_permissions_json_matches_snapshot() {
    let default = rules_path(RULE, "configs", "default.yml");
    let mut cases: Vec<_> = [
        "pass",
        "scopes",
        "fail",
        "flow",
        "suppression",
        "mixed",
        "unresolved",
        "edge",
        "unreadable",
        "permission-suppression",
    ]
    .into_iter()
    .map(|scenario| {
        (
            scenario,
            rules_path(RULE, "fixture", scenario),
            default.clone(),
        )
    })
    .collect();
    for (label, scenario, policy) in [
        ("unresolved-advise", "unresolved", "advise"),
        ("unresolved-ignore", "unresolved", "ignore"),
        ("mixed-advise", "mixed", "advise"),
        ("mixed-ignore", "mixed", "ignore"),
        ("scopes-advise", "scopes", "advise"),
        ("scopes-ignore", "scopes", "ignore"),
    ] {
        cases.push((
            label,
            rules_path(RULE, "fixture", scenario),
            rules_path(RULE, "configs", &format!("{policy}.yml")),
        ));
    }
    let scope = rules_path(RULE, "fixture", "scope");
    cases.push(("scope", scope.clone(), scope.join(".no-mistakes.yml")));
    let custom = rules_path(RULE, "fixture", "custom");
    cases.push((
        "custom-message",
        custom.clone(),
        custom.join(".no-mistakes.yml"),
    ));
    let required = rules_path(RULE, "fixture", "require-workflow");
    cases.push((
        "workflow-permissions-default-off",
        required.clone(),
        default,
    ));
    cases.push((
        "workflow-permissions-required",
        required,
        rules_path(RULE, "configs", "require-workflow.yml"),
    ));
    let ceiling = rules_path(RULE, "fixture", "ceiling");
    for (label, cfg) in [
        ("ceiling-default", "ceiling-default.yml"),
        ("ceiling-scoped", "ceiling-scoped.yml"),
        ("ceiling-advise", "ceiling-advise.yml"),
    ] {
        cases.push((label, ceiling.clone(), rules_path(RULE, "configs", cfg)));
    }
    assert_saved_fixture("github_actions_job_permissions", &cases);
}
