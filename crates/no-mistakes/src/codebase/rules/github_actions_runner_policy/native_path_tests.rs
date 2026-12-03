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
