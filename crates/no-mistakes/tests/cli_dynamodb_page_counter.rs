use std::path::PathBuf;

#[test]
fn dynamodb_page_counter_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/page-counter");
    let config = root.join(".no-mistakes.yml");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_page_counter",
        &[("page-counter", root, config)],
        &[],
        &[],
    );
    let unbounded: Vec<_> = reports["page-counter"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|rule| rule["message"].as_str().unwrap().starts_with("Unbounded"))
        .map(|rule| {
            (
                rule["file"].as_str().unwrap(),
                rule["line"].as_u64().unwrap(),
            )
        })
        .collect();
    // The counter's name does not matter. A counter that never grows, one that
    // is reset, and a loop without a limit stay unbounded.
    assert_eq!(
        unbounded,
        [
            ("src/pages.rs", 25),
            ("src/pages.rs", 34),
            ("src/pages.ts", 27),
            ("src/pages.ts", 36),
            ("src/pages.ts", 47),
        ]
    );
}
