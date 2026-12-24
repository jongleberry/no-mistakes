use std::path::PathBuf;

/// `Card.tsx` has no story and must be reported next to the scoped rule. The
/// scoped rule checks the test files of the project and no production file.
#[test]
fn check_json_snapshot_rule_scope_keeps_findings_of_other_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/test-no-unmocked-dynamic-imports/fixture/project-scope");
    crate::check_json_snapshot::assert_saved_fixture(
        "rule_scope_test_files",
        &[("projects", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
