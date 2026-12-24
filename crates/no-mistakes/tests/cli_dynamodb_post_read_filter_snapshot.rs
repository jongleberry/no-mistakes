use std::path::PathBuf;

#[test]
fn dynamodb_filter_variables_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/filter-variables");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_filter_variables",
        &[
            ("advise", root.clone(), root.join(".no-mistakes.yml")),
            ("report", root.clone(), root.join("report.yml")),
        ],
        &[],
        &[],
    );
    assert_eq!(reports["report"]["exitCode"], 1);
}

#[test]
fn dynamodb_native_filter_variables_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/filter-variables-native");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_filter_variables_native",
        &[("report", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    assert_eq!(reports["report"]["exitCode"], 1);
    let mut filtered: Vec<_> = reports["report"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["target"] == "post-read-filtering")
        .map(|finding| {
            (
                finding["file"].as_str().unwrap(),
                finding["line"].as_u64().unwrap(),
            )
        })
        .collect();
    filtered.sort_unstable();
    let expected = [
        ("src/Filters.cs", [7, 12, 17, 23, 28, 59, 64].as_slice()),
        ("src/Filters.swift", &[5, 10, 15, 21, 26]),
        ("src/filters.go", &[12, 21, 30, 39, 54]),
        ("src/filters.rs", &[4, 8, 12, 16, 20, 24, 32]),
    ];
    let expected: Vec<_> = expected
        .iter()
        .flat_map(|&(file, lines)| lines.iter().map(move |&line| (file, line)))
        .collect();
    assert_eq!(filtered, expected);
}
