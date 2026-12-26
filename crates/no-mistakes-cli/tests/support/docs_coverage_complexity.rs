use super::{read, repo_root, rule_ids_from_source};

#[test]
fn complexity_is_in_the_public_rule_inventory() {
    let rule = "complexity";
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    for path in [
        "docs/rules/complexity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
    ] {
        let content = read(&root.join(path));
        assert!(content.contains(rule), "{path}");
        assert!(content.contains("baselineFile"), "{path}");
        assert!(content.contains("countOptionalChaining"), "{path}");
    }
}

#[test]
fn crap_is_in_the_public_rule_inventory() {
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains("crap"));
    for path in [
        "docs/rules/crap.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "docs/feature-parity.md",
    ] {
        assert!(read(&root.join(path)).contains("`crap`"), "{path}");
    }
}

#[test]
fn complexity_file_limit_usage_lives_in_the_skill() {
    let root = repo_root();
    let page = read(&root.join("docs/rules/complexity.md"));
    let reference =
        read(&root.join("plugins/no-mistakes/skills/no-mistakes/references/rules/complexity.md"));
    assert!(page.contains("## File totals"));
    for usage in ["\"fileTotals\"", "no-mistakes-disable-file complexity"] {
        assert!(reference.contains(usage), "{usage}");
        assert!(!page.contains(usage), "{usage}");
    }
}
