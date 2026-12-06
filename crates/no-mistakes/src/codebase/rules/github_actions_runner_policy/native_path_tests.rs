#![cfg(unix)]

use super::*;
use crate::codebase::ts_source::FileInventory;
use std::sync::Arc;

#[test]
fn literal_backslashes_do_not_make_a_workflow_or_satisfy_required_jobs() {
    let root = crate::test_support::rule_fixture_root(RULE_ID)
        .join("native-path")
        .canonicalize()
        .unwrap();
    let fake = root.join(".github\\workflows\\ci.yml");
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../../../test-cases/rules/github-actions-runner-policy/fixture/native-path/.no-mistakes.yml"
    )).unwrap();
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(
        &fake,
    ))));
    let report =
        diagnostics_with_files_and_sources(&root, &config, &[fake], &sources, false).unwrap();
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert_eq!(sources.physical_read_count(), 0);
}

#[test]
fn diagnostics_with_coverage_tracks_excluded_workflow_deferral_for_bare_required_jobs() {
    let root = crate::test_support::rule_fixture_root(RULE_ID).join("main");
    let ci = root.join(".github/workflows/ci.yml");
    let excluded = root.join(".github/workflows/excluded.yml");
    let files = [ci.clone(), excluded.clone()];
    let sources = SourceStore::new(Arc::new(FileInventory::from_paths(&files)));

    let unselected_config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      allowedLabels:\n        - fleet-small\n        - fleet-large\n        - fleet-gpu\n      requiredJobs:\n        deploy: fleet-large\n      excludePaths:\n        - .github/workflows/excluded.yml\n",
    )
    .unwrap();
    let (_, excluded_covered) = diagnostics_with_coverage(
        &root,
        &unselected_config,
        &files,
        &sources,
        false,
    )
    .unwrap();
    assert!(!excluded_covered);

    let local_root = crate::test_support::rule_fixture_root(RULE_ID).join("symlink-root");
    let local = local_root.join(".github/workflows/local.yml");
    let local_sources =
        SourceStore::new(Arc::new(FileInventory::from_paths(std::slice::from_ref(&local))));
    let full_config: NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: github-actions-runner-policy\n    scope: repository\n    options:\n      allowedLabels:\n        - fleet\n      requiredJobs:\n        deploy: fleet\n",
    )
    .unwrap();
    let (_, full_covered) = diagnostics_with_coverage(
        &local_root,
        &full_config,
        &[local],
        &local_sources,
        false,
    )
    .unwrap();
    assert!(full_covered);
}
