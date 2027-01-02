use super::{compute, render, tests::args, Format};

#[test]
fn picked_members_are_possible_calls_and_literal_separators_count_as_lines() {
    let fixture =
        crate::codebase::queries::test_support::materialize_root_fixture("picked-callers");
    let root = crate::codebase::ts_resolver::normalize_path(fixture.path());
    let report = compute(&args(root.clone(), "lib/ink.ts", "dye")).unwrap();
    let value = serde_json::to_value(&report).unwrap();
    assert_eq!(
        value["callSites"],
        serde_json::json!([
            {"file":"lib/ink.ts","line":5,"argCount":1,"hasSpread":false,"args":["number"]},
            {"file":"tests/context.ts","line":2,"caller":"sample","argCount":1,"hasSpread":false,"args":["number"],"possible":true},
            {"file":"tests/context.ts","line":8,"argCount":1,"hasSpread":false,"args":["number"],"possible":true},
            {"file":"tests/use.ts","line":3,"argCount":1,"hasSpread":false,"args":["number"]}
        ])
    );
    let mut human = Vec::new();
    render(&report, Format::Human, &mut human).unwrap();
    let text = String::from_utf8(human).unwrap();
    assert!(
        text.contains("tests/context.ts:2 sample(number) (uncertain)"),
        "{text}"
    );
    let class = compute(&args(root.clone(), "lib/ink.ts", "Pigment")).unwrap();
    assert_eq!(class.call_sites[0].line, 7);
    let factory = compute(&args(root, "lib/ink.ts", "Paint")).unwrap();
    assert_eq!(factory.call_sites.len(), 1);
    assert_eq!(factory.call_sites[0].file, "tests/use.ts");
}
