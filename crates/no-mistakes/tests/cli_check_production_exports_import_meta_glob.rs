use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn production_exports_import_meta_glob_json_matches_snapshot() {
    let cases = ["loads", "unknown", "held", "narrowed", "aliased"].map(|case| {
        let root = rules_path(
            "production-exports-only-used-by-tests",
            "fixture",
            &format!("import-meta-glob/{case}"),
        );
        (case, root.clone(), root.join(".no-mistakes.yml"))
    });
    assert_saved_fixture("production_exports_import_meta_glob", &cases);
}
