use super::{read, repo_root, rule_ids_from_source};

#[test]
fn test_reliability_rules_are_in_the_public_rule_inventory() {
    let root = repo_root();
    for rule in ["test-no-retries", "playwright-no-serial"] {
        for path in [
            "docs/rules/README.md",
            "docs/configuration/rules.md",
            "docs/cli/check.md",
            "docs/node-api.md",
            "docs/feature-parity.md",
        ] {
            assert!(read(&root.join(path)).contains(rule), "{rule}: {path}");
        }
    }
}

#[test]
fn test_no_duplicate_bodies_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::test_no_duplicate_bodies::RULE_ID;
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    assert!(root.join(format!("docs/rules/{rule}.md")).is_file());
    for doc in [
        "docs/cli/check.md",
        "docs/configuration/rules.md",
        "docs/node-api.md",
    ] {
        assert!(read(&root.join(doc)).contains(rule), "{doc} omits {rule}");
    }
}
