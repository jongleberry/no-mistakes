use super::check_json_snapshot;

#[test]
fn caller_alias_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/caller-alias");
    check_json_snapshot::assert_saved_fixture(
        "caller_alias",
        &[("members", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn caller_alias_offset_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/caller-alias-offset");
    check_json_snapshot::assert_saved_fixture(
        "caller_alias_offset",
        &[
            ("ignore", root.clone(), root.join("ignore.yml")),
            ("advise", root.clone(), root.join("advise.yml")),
        ],
    );
}

#[test]
fn caller_alias_offset_latin1_check_json_snapshot() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/caller-alias-offset-latin1");
    check_json_snapshot::assert_saved_fixture(
        "caller_alias_offset_latin1",
        &[("advise", root.clone(), root.join("advise.yml"))],
    );
}
