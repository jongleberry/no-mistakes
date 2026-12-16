use std::path::PathBuf;

#[test]
fn dynamodb_static_followups_match_at_both_job_counts() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/static-followups");
    let mut cases = Vec::new();
    for language in ["typescript", "rust"] {
        let root = base.join("languages");
        cases.push((language, root.clone(), root.join(format!("{language}.yml"))));
    }
    for name in ["conditions", "shared", "joins", "paginators"] {
        let root = base.join(name);
        cases.push((name, root.clone(), root.join(".no-mistakes.yml")));
    }
    crate::check_json_snapshot::assert_saved_fixture("dynamodb_static_followups", &cases);
}
