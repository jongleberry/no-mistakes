use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/postgres-catalog-supplement/object-replay")
}

#[test]
fn postgres_supplement_object_replay_check_json_snapshot() {
    let root = fixture();
    super::check_json_snapshot::assert_saved_fixture(
        "postgres_supplement_object_replay",
        &[(
            "object_replay",
            root.clone(),
            root.join("object-replay.yml"),
        )],
    );
}
