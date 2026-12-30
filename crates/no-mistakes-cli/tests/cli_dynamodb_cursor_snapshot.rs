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
    let kept: Vec<_> = findings
        .iter()
        .filter(|finding| finding["file"] != "dropped.ts")
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
            )
        })
        .collect();
    // These loops follow the cursor, but have no page cap.
    let loops = [217, 298, 317, 331].map(|line| ("returned.ts", line, "unbounded-paginator"));
    assert_eq!(kept, loops);
    let overwritten = findings
        .iter()
        .any(|finding| finding["file"] == "dropped.ts" && finding["line"] == 191);
    assert!(overwritten, "`...overrides` can replace the key");
}

#[test]
fn dynamodb_page_helper_check_json_snapshot() {
    let root = fixture("page-helper");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_page_helper",
        &[("page-helper", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rules = reports["page-helper"]["report"]["rules"]
        .as_array()
        .unwrap();
    let mut actual: Vec<_> = rules
        .iter()
        .map(|rule| {
            (
                rule["line"].as_u64().unwrap(),
                rule["target"].as_str().unwrap(),
            )
        })
        .collect();
    actual.sort_unstable();
    assert_eq!(
        actual,
        [
            (15, "unanalyzable"),
            (17, "dropped-continuation-token"),
            (24, "dropped-continuation-token"),
            (40, "unanalyzable"),
        ]
    );
}
