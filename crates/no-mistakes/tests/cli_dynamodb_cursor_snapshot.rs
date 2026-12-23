use std::path::PathBuf;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture")
        .join(name)
}

#[test]
fn dynamodb_encoded_cursor_check_json_snapshot() {
    let root = fixture("encoded-cursor");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_encoded_cursor",
        &[(
            "encoded-cursor",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    assert_eq!(reports["encoded-cursor"]["exitCode"], 1);
    let findings = reports["encoded-cursor"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(findings
        .iter()
        .all(|finding| finding["file"] == "dropped.ts"));
}
