use std::path::PathBuf;

fn assert_filtered_lines(report: &serde_json::Value, expected: &[(&str, &[u64])]) {
    let mut filtered: Vec<_> = report["report"]["rules"]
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
    let expected: Vec<_> = expected
        .iter()
        .flat_map(|&(file, lines)| lines.iter().map(move |&line| (file, line)))
        .collect();
    assert_eq!(filtered, expected);
}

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
    assert_filtered_lines(
        &reports["report"],
        &[
            ("src/Filters.cs", &[7, 12, 17, 23, 28, 59, 64]),
            ("src/Filters.swift", &[5, 10, 15, 21, 26]),
            ("src/filters.go", &[12, 21, 30, 39, 54]),
            ("src/filters.rs", &[4, 8, 12, 16, 20, 24, 32]),
        ],
    );
}

#[test]
fn dynamodb_conditional_filters_check_json_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/conditional-filters");
    let reports = crate::check_json_snapshot::assert_saved_fixture_report(
        "dynamodb_access_safety_conditional_filters",
        &[("report", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    assert_eq!(reports["report"]["exitCode"], 1);
    assert_filtered_lines(
        &reports["report"],
        &[
            ("src/assigned.ts", &[8, 17, 27, 42, 48, 54, 107]),
            ("src/spread.ts", &[8, 12, 16, 20, 31, 35, 46, 57]),
            ("src/values.rs", &[4, 13, 19, 25, 37, 49, 107, 116]),
        ],
    );
    let items: Vec<_> = reports["report"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|finding| finding["file"] == "src/items.rs")
        .map(|finding| {
            let target = finding["target"].as_str().unwrap();
            (finding["line"].as_u64().unwrap(), target)
        })
        .collect();
    // The other functions of that file write a correct item on every path.
    assert_eq!(
        items,
        [
            (31, "missing-tenant-key"),
            (40, "missing-tenant-key"),
            (49, "missing-tenant-key"),
            (59, "missing-tenant-key"),
            (69, "missing-tenant-key"),
            (99, "unanalyzable"),
        ]
    );
}
