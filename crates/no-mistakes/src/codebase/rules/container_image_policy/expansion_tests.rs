use super::*;
use crate::codebase::ts_source::FileInventory;
use std::sync::Arc;

#[test]
fn modifier_expansion_evaluates_alternate_image_while_keeping_plain_expansions() {
    let fixtures = crate::test_support::rule_fixture_root(RULE_ID);
    let root = fixtures.join("expansion-modifier");
    let config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: container-image-policy\n    scope: repository\n    options:\n      allowedRegistries:\n        - ghcr.io\n",
    )
    .unwrap();
    let files = vec![root.join("Dockerfile")];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));
    let diagnostics =
        diagnostics_with_files_and_sources(&root, &config, &files, &sources, false).unwrap();
    assert!(diagnostics.advisories.is_empty(), "{:?}", diagnostics.advisories);
    assert_eq!(diagnostics.findings.len(), 1, "{:?}", diagnostics.findings);
    assert_eq!(diagnostics.findings[0].line, 2);
    assert!(
        diagnostics.findings[0].message.contains("external.example/app:1"),
        "{}",
        diagnostics.findings[0].message
    );
}
