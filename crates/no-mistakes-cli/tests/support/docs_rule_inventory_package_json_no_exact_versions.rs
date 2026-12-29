use super::rule_docs_helpers::{read, repo_root, rule_ids_from_source};

#[test]
fn package_json_no_exact_versions_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::PACKAGE_JSON_NO_EXACT_VERSIONS;
    assert_eq!(rule, "package-json-no-exact-versions");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = read(&crate::docs_rule_pages::reference_path(&root, rule));
    for phrase in [
        "allowedPackages",
        "excludePaths",
        "npm:alias-target@1.2.3",
        "workspace:",
        "catalog:",
        "file:",
        "link:",
        "Individual files",
        "unanalyzable",
        "no-mistakes-disable-file",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for path in [
        "docs/rules/README.md",
        "docs/cli/check.md",
        "docs/node-api.md",
        "docs/configuration/rules.md",
        "plugins/no-mistakes/skills/no-mistakes/references/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "docs/feature-parity.md",
        "plugins/no-mistakes/skills/no-mistakes/references/limits-and-fallbacks.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}
