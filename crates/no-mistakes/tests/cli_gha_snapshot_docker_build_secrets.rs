use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "docker-build-secrets";

#[test]
fn docker_build_secrets_json_matches_snapshot() {
    let policy = rules_path(RULE, "configs", "policy.yml");
    let mut cases: Vec<_> = ["pass", "fail", "suppression", "unresolved"]
        .into_iter()
        .map(|scenario| {
            (
                scenario,
                rules_path(RULE, "fixture", scenario),
                policy.clone(),
            )
        })
        .collect();
    for config in ["empty", "advise", "ignore"] {
        let scenario = if config == "empty" {
            "fail"
        } else {
            "unresolved"
        };
        cases.push((
            config,
            rules_path(RULE, "fixture", scenario),
            rules_path(RULE, "configs", &format!("{config}.yml")),
        ));
    }
    for scenario in [
        "adoption",
        "clean",
        "uncertain",
        "script-dir",
        "script-dir-variants",
        "script-dir-uncertain",
        "prefix-assignments",
        "prefix-assignments-uncertain",
        "env-references",
        "env-references-clean",
        "script-unknown-cd",
        "script-unknown-cd-clean",
        "wrappers",
        "wrappers-clean",
    ] {
        let root = rules_path(RULE, "fixture", scenario);
        cases.push((scenario, root.clone(), root.join(".no-mistakes.yml")));
    }
    assert_saved_fixture("docker_build_secrets", &cases);
}
