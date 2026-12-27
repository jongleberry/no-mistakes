use super::{materialize, run_plan};

#[test]
fn chained_playwright_ids_keep_each_call() {
    let fixture = materialize(
        "../test-cases/check-runner/playwright-unique-test-ids/fixture",
        "oriole-chains",
    );
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    let edges = report["edges"].as_array().unwrap();
    for name in [
        "literal first",
        "literal last",
        "two constants",
        "two literals",
        "loop reads",
        "loop of",
        "loop in",
    ] {
        let mut values = edges
            .iter()
            .filter(|edge| edge["testName"] == name && edge["attribute"] == "data-pw")
            .map(|edge| edge["value"].as_str().unwrap())
            .collect::<Vec<_>>();
        values.sort_unstable();
        let expected: &[&str] = match name {
            "loop of" | "loop in" => &["row"],
            _ => &["row", "save"],
        };
        assert_eq!(values, expected, "{name}: {report}");
    }
}

#[test]
fn imported_playwright_selector_uses_the_local_binding_and_configured_attribute() {
    let fixture = materialize(
        "../test-cases/check-runner/playwright-unique-test-ids/fixture",
        "data-pw-audit",
    );
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    let mut edges = report["edges"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|edge| edge["attribute"] == "data-pw")
        .map(|edge| {
            match edge["testName"].as_str().unwrap() {
                "named write" | "namespace write" | "namespace escape" => {
                    assert_eq!(edge["line"], 10);
                }
                "default write" | "escaped write" => assert_eq!(edge["line"], 9),
                "duplicate import escape" => assert_eq!(edge["line"], 12),
                _ => {}
            }
            (
                edge["testName"].as_str().unwrap(),
                edge["value"].as_str().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    edges.sort_unstable();
    assert_eq!(
        edges,
        [
            ("default write", "pw-direct"),
            ("duplicate import escape", "pw-direct"),
            ("escaped write", "pw-direct"),
            ("member writes", "pw-direct"),
            ("member writes", "pw-direct"),
            ("named write", "pw-direct"),
            ("namespace escape", "pw-direct"),
            ("namespace write", "pw-direct"),
            ("pw selectors", "pw-direct"),
            ("pw selectors", "pw-imported"),
            ("shadowed binding", "pw-direct"),
        ]
    );
}
