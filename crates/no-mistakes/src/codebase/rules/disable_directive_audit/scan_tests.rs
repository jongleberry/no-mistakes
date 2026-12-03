use super::scan::{scan_scopes, UNUSED_DISABLE_DIRECTIVE};
use super::scopes::FileCommentScope;
use super::selector_exclusions::SelectorExclusions;
use crate::codebase::rules::source_access::source_store_for_files;
use std::collections::BTreeMap;

#[test]
fn missing_guarded_workflow_reports_a_read_failure_only_during_hygiene_audits() {
    let root = super::tests::root();
    let path = root.join(".github/workflows/missing.yml");
    let sources = source_store_for_files(std::slice::from_ref(&path));
    sources.guard_workflows([path.clone()]);
    let scopes = BTreeMap::from([(path, FileCommentScope::default())]);
    let exclusions = SelectorExclusions::default();

    let (comments, failures) = scan_scopes(&root, &exclusions, &scopes, &sources, true);
    assert!(comments.is_empty());
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].rule, UNUSED_DISABLE_DIRECTIVE);
    assert_eq!(failures[0].file, ".github/workflows/missing.yml");

    let (comments, failures) = scan_scopes(&root, &exclusions, &scopes, &sources, false);
    assert!(comments.is_empty());
    assert!(failures.is_empty());
    assert_eq!(sources.physical_read_count(), 0);
}
