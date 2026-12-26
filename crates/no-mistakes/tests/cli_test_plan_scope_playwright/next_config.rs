use super::{materialize, run_plan};

#[test]
fn next_config_local_paths_reach_the_destination_page() {
    let fixture = materialize("../test-cases/playwright", "larch-mappings");
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    let edges = report["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 6);
    for edge in edges {
        if edge["url"] == "/notes/6" {
            assert_eq!(edge["route"], "/notes/:id");
            continue;
        }
        if edge["url"] == "/list" {
            assert_eq!(edge["route"], "/list");
            continue;
        }
        assert_eq!(edge["routeFile"], "app/trees/[id]/page.tsx");
        assert_eq!(edge["route"], "/trees/:id");
    }
    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--changed-file",
        "app/trees/[id]/page.tsx",
        "--format",
        "json",
    ]);
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 3);
    let coverage = run_plan(&["playwright", "check", "--root", root, "--json"]);
    assert_eq!(coverage["summary"]["totalRoutes"], 3);
    assert_eq!(coverage["summary"]["coveredRoutes"], 3);
}

#[test]
fn next_config_unproven_destinations_do_not_supply_edges() {
    for (name, source) in [
        (
            "condition",
            include_str!("../../../../test-cases/playwright/larch-controls/condition.ts"),
        ),
        (
            "spread",
            include_str!("../../../../test-cases/playwright/larch-controls/spread.ts"),
        ),
        (
            "base-path",
            include_str!("../../../../test-cases/playwright/larch-controls/base-path.ts"),
        ),
    ] {
        let mappings = no_mistakes_ts_facts::ast::with_program(
            std::path::Path::new("next.config.ts"),
            source,
            |program, _| {
                no_mistakes_playwright::nextjs_redirect_destinations::mappings::collect(program)
            },
        )
        .unwrap();
        assert!(mappings.is_empty(), "{name}");
    }
}
