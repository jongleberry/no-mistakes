use super::{materialize, run_plan};

#[test]
fn standalone_selector_only_graph_follows_a_rewrite_to_page_text() {
    use no_mistakes::codebase::dependencies::{graph::GraphBuildPlan, DepGraph, NodeId, TsConfig};
    let fixture = materialize("../test-cases/playwright", "larch-mappings");
    let root = fixture.path();
    let plan = GraphBuildPlan {
        playwright_selectors: true,
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(root, &TsConfig::default(), plan).unwrap();
    let spec = NodeId::file(root.join("specs/aliases.spec.ts"));
    let deps = graph.deps_of(&[spec], None, None);
    let page = NodeId::file(root.join("app/trees/[id]/page.tsx"));
    assert!(deps.iter().any(|dep| dep.node == page));
}

#[test]
fn standalone_graph_maps_the_same_aliases() {
    use no_mistakes::codebase::dependencies::{DepGraph, NodeId, TsConfig};
    let fixture = materialize("../test-cases/playwright", "larch-mappings");
    let root = fixture.path();
    let graph = DepGraph::build(root, &TsConfig::default()).unwrap();
    let spec = NodeId::file(root.join("specs/aliases.spec.ts"));
    let deps = graph.deps_of(&[spec], None, None);
    let paths: Vec<_> = deps.iter().filter_map(|dep| dep.node.as_file()).collect();
    assert!(paths.contains(&root.join("app/trees/[id]/page.tsx").as_path()));
    assert!(!paths.contains(&root.join("app/past/page.tsx").as_path()));
}

#[test]
fn redirected_only_page_leaves_no_coverage_obligation() {
    let fixture = materialize("../test-cases/playwright", "larch-endpoint");
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "check", "--root", root, "--json"]);
    assert_eq!(report["summary"]["totalRoutes"], 0);
}

#[test]
fn next_config_local_paths_reach_the_destination_page() {
    let fixture = materialize("../test-cases/playwright", "larch-mappings");
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    let edges = report["edges"].as_array().unwrap();
    let routes: Vec<_> = edges
        .iter()
        .filter(|edge| edge["kind"] == "route")
        .collect();
    assert_eq!(routes.len(), 7);
    assert!(routes
        .iter()
        .any(|edge| edge["testFile"] == "integration/list.test.ts"));
    for edge in routes {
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
    let warning = &plan["warnings"][0];
    assert_eq!(warning["type"], "playwright-navigation-unresolved");
    assert!(warning["message"]
        .as_str()
        .unwrap()
        .contains("possible.spec.ts"));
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
