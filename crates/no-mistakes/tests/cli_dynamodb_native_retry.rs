use std::path::PathBuf;

#[test]
fn native_retry_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/native-retry");
    let config = root.join(".no-mistakes.yml");
    crate::check_json_snapshot::assert_saved_fixture(
        "native_retry",
        &[("native-retry", root, config)],
    );
}

#[test]
fn native_review_check_json_snapshot() {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture");
    for name in [
        "native-review",
        "retry-exhaustion",
        "retry-review",
        "retry-continuations",
        "retry-failures",
        "retry-chunked",
        "retry-carried",
        "retry-carried-issue",
        "native-unresolved",
        "native-outcomes",
        "go-item-policies",
    ] {
        let root = base.join(name);
        let config = root.join(".no-mistakes.yml");
        crate::check_json_snapshot::assert_saved_fixture(name, &[(name, root, config)]);
    }
}
