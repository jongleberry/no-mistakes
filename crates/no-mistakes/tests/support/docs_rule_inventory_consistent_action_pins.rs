use super::rule_docs_helpers::{read, repo_root, rule_ids_from_source};

#[test]
fn github_actions_consistent_action_pins_is_documented() {
    let rule = no_mistakes::codebase::rules::GITHUB_ACTIONS_CONSISTENT_ACTION_PINS;
    assert_eq!(rule, "github-actions-consistent-action-pins");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = read(&crate::docs_rule_pages::RulePages::load(&root).rule_page_path(rule));
    for phrase in [
        "excludePaths",
        "no-mistakes-disable-file",
        "no-mistakes-disable-line",
        "no-mistakes-disable-next-line",
        "docker://",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}
