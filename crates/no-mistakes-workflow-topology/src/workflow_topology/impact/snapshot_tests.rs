use super::is_workflow_tree;

#[test]
fn descends_only_to_workflow_directories() {
    assert!(is_workflow_tree(".github"));
    assert!(is_workflow_tree(".github/workflows"));
    assert!(!is_workflow_tree(".github/workflows/reusable"));
    assert!(!is_workflow_tree(".github/actions"));
    assert!(!is_workflow_tree(".github/ISSUE_TEMPLATE"));
}

#[test]
fn nested_data_files_do_not_force_global_fallback() {
    let report = super::super::tests::report("nested-data");
    assert_eq!(report.changed_paths.len(), 2);
    assert!(report.diagnostics.is_empty());
    assert!(!report.global_fallback);
    assert!(report.affected_workflows.is_empty());
    assert!(report.affected_root_job_ids.is_empty());
}
