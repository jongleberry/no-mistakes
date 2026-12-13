use super::{read, repo_root, rule_ids_from_source};

#[test]
fn csp_allowed_origins_is_in_the_public_rule_inventory() {
    let rule = "csp-allowed-origins";
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    for path in [
        "docs/rules/csp-allowed-origins.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
    ] {
        let content = read(&root.join(path));
        assert!(content.contains(rule), "{path}");
        assert!(content.contains("cspFiles"), "{path}");
    }
}
