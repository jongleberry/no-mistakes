use crate::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

#[test]
fn python_walker_followups_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture");
    let followups = base.join("python-walker-followups");
    let demo = base.join("python-walker-demo");
    assert_saved_fixture(
        "python_walker_followups",
        &[
            (
                "python-walker-followups",
                followups.clone(),
                followups.join(".no-mistakes.yml"),
            ),
            (
                "python-walker-demo",
                demo.clone(),
                demo.join(".no-mistakes.yml"),
            ),
        ],
    );
}
