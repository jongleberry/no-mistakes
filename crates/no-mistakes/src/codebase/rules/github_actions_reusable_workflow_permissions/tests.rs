use super::*;
use crate::codebase::ts_source::FileInventory;
use std::sync::Arc;

#[test]
fn borrowed_permissions_entrypoint_agrees_with_shared_sources() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("main")
        .canonicalize()
        .unwrap();
    let paths =
        ["publish.yml", "release.yml"].map(|file| root.join(".github/workflows").join(file));
    let config = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
",
    )
    .unwrap();
    let inventory = Arc::new(FileInventory::from_paths(&paths));
    let sources = SourceStore::new(inventory);
    let borrowed = check_with_files(&root, &config, &paths).unwrap();
    let shared = check_with_files_and_sources(&root, &config, &paths, &sources, false).unwrap();
    assert!(borrowed
        .iter()
        .any(|finding| finding.message.contains("without granting")));
    assert_eq!(borrowed, shared);
}

#[test]
fn unavailable_workflows_keep_permissions_advisories_and_custom_messages() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("source-shapes")
        .canonicalize()
        .unwrap();
    let paths = ["caller.yml", "broken.yml", "jobless.yml", "unavailable.yml"]
        .map(|file| root.join(".github/workflows").join(file));
    let config = serde_yaml::from_str(
        "
rules:
  - rule: github-actions-reusable-workflow-permissions
    scope: repository
    message: workflow permissions could not be compared
    options:
      unanalyzable: advise
",
    )
    .unwrap();
    let inventory = Arc::new(FileInventory::from_paths(&paths));
    let sources = SourceStore::new(inventory);
    let report =
        diagnostics_with_files_and_sources(&root, &config, &paths, &sources, false).unwrap();
    assert!(report.findings.is_empty());
    let targets = report
        .advisories
        .iter()
        .map(|finding| (finding.file.as_str(), finding.line))
        .collect::<Vec<_>>();
    assert_eq!(
        targets,
        [
            (".github/workflows/broken.yml", 1),
            (".github/workflows/caller.yml", 5),
            (".github/workflows/unavailable.yml", 1),
        ]
    );
    assert!(report
        .advisories
        .iter()
        .all(|finding| finding.message == "workflow permissions could not be compared"));
}
