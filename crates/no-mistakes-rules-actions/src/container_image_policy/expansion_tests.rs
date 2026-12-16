use super::*;
use crate::rules::tests::{TestActionsHost, TestConfig};

#[test]
fn modifier_expansion_evaluates_alternate_image_while_keeping_plain_expansions() {
    let fixtures = crate::rules::tests::rule_fixture_root(RULE_ID);
    let root = fixtures.join("expansion-modifier");
    let config: TestConfig = serde_yaml::from_str(
        "rules:\n  - rule: container-image-policy\n    scope: repository\n    options:\n      allowedRegistries:\n        - ghcr.io\n",
    )
    .unwrap();
    let files = vec![root.join("Dockerfile")];
    let sources = TestActionsHost::new(&root, &config);
    let diagnostics = evaluate(&sources, &files, false).unwrap();
    assert!(
        diagnostics.advisories.is_empty(),
        "{:?}",
        diagnostics.advisories
    );
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 2);
    assert!(
        diagnostics.findings[0]
            .message
            .contains("external.example/app:1"),
        "{}",
        diagnostics.findings[0].message
    );
}
