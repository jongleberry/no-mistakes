#[test]
fn playwright_tracks_named_project_visits_outside_runner_directory() {
    let plan = plan_for_src_app_page("playwright-named-visit");
    let selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|spec| (&spec["test_file"], &spec["reasons"][0]["via"]))
        .collect();
    assert_eq!(
        json!(selected),
        json!([
            ["browser/visit.spec.ts", ["route"]],
            ["extra/read.spec.ts", ["route"]],
            ["extra/tile.spec.ts", ["selector"]]
        ]),
        "{plan}"
    );
}
