use super::super::check_json_snapshot::assert_saved_fixture_report;
use super::rule;
use serde_json::Value;

/// `(file, line)` of every item in one list of a report.
fn places(report: &Value, list: &str) -> Vec<(String, u64)> {
    let mut places: Vec<_> = report[list]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["file"].as_str().unwrap().to_owned(),
                item["line"].as_u64().unwrap(),
            )
        })
        .collect();
    places.sort();
    places
}

/// The reported lines of one file.
fn in_source(places: &[(String, u64)], file: &str) -> Vec<u64> {
    places
        .iter()
        .filter(|(found, _)| found == file)
        .map(|(_, line)| *line)
        .collect()
}

#[test]
fn query_reached_per_item_table_calls_check_json_snapshot() {
    let dir = "query-reached-per-item/table-calls/policy";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_table_calls",
        &[
            rule("report", dir, "report.yml"),
            rule("advise", dir, "advise.yml"),
            rule("ignore", dir, "ignore.yml"),
        ],
        &[],
        &[],
    );
    let named_call = ("src/issue.ts".to_owned(), 14);
    let reported = places(&result["report"]["report"], "rules");
    assert_eq!(in_source(&reported, "src/issue.ts"), [8, 14]);
    assert_eq!(in_source(&reported, "src/quiet-loops.ts"), [0; 0]);
    assert_eq!(in_source(&reported, "src/quiet-values.ts"), [0; 0]);
    assert_eq!(
        in_source(&reported, "src/reported.ts"),
        [26, 30, 34, 38, 42, 46, 50, 54, 60, 67, 72, 77, 81, 85, 89, 93, 97, 102, 107, 115],
    );
    // `advise` moves the same calls out of the findings, and `ignore` drops them.
    let advise = &result["advise"]["report"];
    assert_eq!(places(advise, "rules"), std::slice::from_ref(&named_call));
    let mut advised = places(advise, "advisories");
    advised.push(named_call.clone());
    advised.sort();
    assert_eq!(advised, reported);
    let ignore = &result["ignore"]["report"];
    assert_eq!(places(ignore, "rules"), [named_call]);
}

#[test]
fn query_reached_per_item_table_calls_exemptions_check_json_snapshot() {
    let dir = "query-reached-per-item/table-calls/exempt";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_table_calls_exempt",
        &[
            rule("none", dir, "none.yml"),
            rule("exempt", dir, "exempt.yml"),
        ],
        &[],
        &[],
    );
    let run = "src/run.ts".to_owned();
    assert_eq!(
        places(&result["none"]["report"], "rules"),
        [
            ("src/allowed.ts".to_owned(), 7),
            (run.clone(), 11),
            (run.clone(), 15),
            (run.clone(), 19),
            (run.clone(), 25),
            (run.clone(), 32),
        ]
    );
    assert_eq!(places(&result["exempt"]["report"], "rules"), [(run, 32)]);
}

/// Each line that ends in `// reported` in the fixtures, and no other line.
#[test]
fn query_reached_per_item_table_shapes_check_json_snapshot() {
    let dir = "query-reached-per-item/table-calls/shapes";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_table_shapes",
        &[rule("shapes", dir, "names.yml")],
        &[],
        &[],
    );
    let sources = [
        (
            "src/built.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/built.ts"
            ),
        ),
        (
            "src/created.mjs",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/created.mjs"
            ),
        ),
        (
            "src/equals.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/equals.ts"
            ),
        ),
        (
            "src/loaded.js",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/loaded.js"
            ),
        ),
        (
            "src/made.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/made.ts"
            ),
        ),
        (
            "src/members.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/members.ts"
            ),
        ),
        (
            "src/picked.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/picked.ts"
            ),
        ),
        (
            "src/setup.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/setup.ts"
            ),
        ),
        (
            "src/shapes.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/shapes.ts"
            ),
        ),
        (
            "src/writes.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/shapes/src/writes.ts"
            ),
        ),
    ];
    assert_eq!(
        places(&result["shapes"]["report"], "rules"),
        marked(&sources, "// reported")
    );
}

/// The lines of the sources that end in `mark`.
fn marked(sources: &[(&str, &str)], mark: &str) -> Vec<(String, u64)> {
    sources
        .iter()
        .flat_map(|(file, source)| {
            source
                .lines()
                .zip(1..)
                .filter(|(line, _)| line.ends_with(mark))
                .map(|(_, line)| ((*file).to_owned(), line))
        })
        .collect()
}

/// A table that is a parameter is judged at the calls that pass it. A helper's
/// own line is reported, under `report` only, when its table cannot be followed.
#[test]
fn query_reached_per_item_passed_tables_check_json_snapshot() {
    let dir = "query-reached-per-item/table-calls/passed";
    let result = assert_saved_fixture_report(
        "query_reached_per_item_passed_tables",
        &[
            rule("report", dir, "report.yml"),
            rule("ignore", dir, "ignore.yml"),
        ],
        &[],
        &[],
    );
    let sources = [
        (
            "src/buckets.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/passed/src/buckets.ts"
            ),
        ),
        (
            "src/helper-callers.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/passed/src/helper-callers.ts"
            ),
        ),
        (
            "src/helpers.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/passed/src/helpers.ts"
            ),
        ),
        (
            "src/ns-callback.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/passed/src/ns-callback.ts"
            ),
        ),
        (
            "src/pages.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/passed/src/pages.ts"
            ),
        ),
        (
            "src/pool-callers.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/passed/src/pool-callers.ts"
            ),
        ),
        (
            "src/unknown.ts",
            include_str!(
                "../../../test-cases/rules/query-reached-per-item/table-calls/passed/src/unknown.ts"
            ),
        ),
    ];
    let mut expected_report = marked(&sources, "// finding");
    expected_report.extend(marked(&sources, "// unanalyzable"));
    expected_report.sort();
    assert_eq!(
        places(&result["report"]["report"], "rules"),
        expected_report
    );
    assert_eq!(
        places(&result["ignore"]["report"], "rules"),
        marked(&sources, "// finding")
    );
    for policy in ["report", "ignore"] {
        let report = &result[policy]["report"];
        assert_eq!(
            places(report, "advisories"),
            marked(&sources, "// advisory")
        );
    }
}
