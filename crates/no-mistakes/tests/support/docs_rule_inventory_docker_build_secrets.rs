use super::rule_docs_helpers::{read, repo_root, rule_ids_from_source};

#[test]
fn docker_build_secrets_is_documented() {
    let rule = no_mistakes::codebase::rules::DOCKER_BUILD_SECRETS;
    assert_eq!(rule, "docker-build-secrets");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = read(&crate::docs_rule_pages::reference_path(&root, rule));
    for phrase in [
        "secretNames",
        "reportSecretExpressions",
        "buildPushActions",
        "dockerfileGlobs",
        "excludePaths",
        "no-mistakes-disable-file",
        "no-mistakes-disable-line",
        "no-mistakes-disable-next-line",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}
