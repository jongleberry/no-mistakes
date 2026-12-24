use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn production_exports_issue_3221_check_json_snapshot() {
    let mut rows = Vec::new();
    for case in ["unreachable", "imported", "inside-roots", "unknown-closure"] {
        let root = rules_path(
            "production-exports-only-used-by-tests",
            "fixture",
            &format!("issue-3221/{case}"),
        );
        rows.push((case, root.clone(), root.join(".no-mistakes.yml")));
    }
    assert_saved_fixture("production_exports_issue_3221", &rows);
}

/// Production may load `ci/plugins.ts` with an unproven `require()`, so its
/// computed import is reported. A load in a test callback does not count.
#[test]
fn production_exports_conditional_require_check_json_snapshot() {
    let rows = ["production", "test-only"].map(|case| {
        let root = rules_path(
            "production-exports-only-used-by-tests",
            "fixture",
            &format!("conditional-require/{case}"),
        );
        (case, root.clone(), root.join(".no-mistakes.yml"))
    });
    assert_saved_fixture("production_exports_conditional_require", &rows);
}
