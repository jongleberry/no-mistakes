use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

/// Each rule reads `run:` scripts with the same word reader, which must take an
/// escaped quote for a literal character.
#[test]
fn github_actions_escaped_quotes_json_matches_snapshot() {
    let case = |name: &'static str, rule: &str, config: &str| {
        let rule = format!("github-actions-{rule}");
        (
            name,
            rules_path(&rule, "fixture", "escaped-quotes"),
            rules_path(&rule, "configs", config),
        )
    };
    let report = assert_saved_fixture_report(
        "github_actions_escaped_quotes",
        &[
            case(
                "run-command-policy",
                "run-command-policy",
                "escaped-quotes.yml",
            ),
            case(
                "download-integrity",
                "download-integrity",
                "escaped-quotes.yml",
            ),
            case("env-policy", "env-policy", "unused.yml"),
            case(
                "no-insta-snapshot-updates",
                "no-insta-snapshot-updates",
                "enabled.yml",
            ),
            case(
                "workflow-script-paths",
                "workflow-script-paths",
                "policy.yml",
            ),
        ],
        &[],
        &[],
    );
    for name in ["run-command-policy", "download-integrity"] {
        let findings = report[name]["report"]["rules"].as_array().unwrap();
        assert!(
            findings
                .iter()
                .all(|finding| finding["file"] != ".github/workflows/clean.yml"),
            "{name}: {findings:#?}"
        );
    }
}
