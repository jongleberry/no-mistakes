use super::{materialize, run_plan};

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
            ("member writes", "pw-direct"),
            ("member writes", "pw-direct"),
            ("pw selectors", "pw-direct"),
            ("pw selectors", "pw-imported"),
            ("shadowed binding", "pw-direct"),
        ]
    );
}
