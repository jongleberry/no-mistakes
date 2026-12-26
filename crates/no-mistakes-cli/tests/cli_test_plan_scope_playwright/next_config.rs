use super::{materialize, run_plan};

fn change_plan(case: &str, changed: &str) -> serde_json::Value {
    let fixture = materialize("../test-cases/playwright", case);
    let root = fixture.path().to_str().unwrap();
    run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--changed-file",
        changed,
        "--format",
        "json",
    ])
}

#[test]
fn next_config_only_selects_specs_using_a_literal_redirect_or_rewrite() {
    for (case, expected) in [
        (
            "larch-mappings",
            &["specs/aliases.spec.ts", "specs/notes.spec.ts"][..],
        ),
        (
            "larch-server",
            &["specs/market.spec.ts", "specs/old.spec.ts"],
        ),
        ("larch-export", &[]),
    ] {
        let report = change_plan(case, "next.config.ts");
        assert_eq!(report["fallback_triggered"], false, "{case}: {report}");
        let selected = report["selected_tests"].as_array().unwrap();
        let files: Vec<_> = selected
            .iter()
            .map(|spec| spec["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "{case}: {report}");
        if expected.is_empty() {
            assert_eq!(
                report["unaccounted_changed_files"],
                serde_json::json!(["next.config.ts"])
            );
            continue;
        }
        assert!(
            report.get("unaccounted_changed_files").is_none(),
            "{report}"
        );
        for spec in selected {
            assert_eq!(
                spec["reasons"],
                serde_json::json!([{
                    "changed_file": "next.config.ts",
                    "path": ["next.config.ts", spec["test_file"]],
                    "via": ["route"]
                }])
            );
        }
        assert_eq!(report["groups"][1]["type"], "coverage");
        assert_eq!(report["groups"][1]["selected"], serde_json::json!(expected));
    }
}

#[test]
fn destination_changes_include_direct_visits_and_only_served_aliases() {
    for (case, expected) in [
        (
            "larch-server",
            &[
                "specs/direct.spec.ts",
                "specs/market.spec.ts",
                "specs/old.spec.ts",
            ][..],
        ),
        (
            "larch-export",
            &["specs/direct.spec.ts", "specs/old.spec.ts"],
        ),
    ] {
        let report = change_plan(case, "app/orchard/page.tsx");
        let specs: Vec<_> = report["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["test_file"].as_str().unwrap())
            .collect();
        assert_eq!(specs, expected, "{case}: {report}");
    }
}

#[test]
fn aliases_fold_case_without_changing_page_paths() {
    let fixture = materialize("../test-cases/playwright", "larch-case");
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    let edges = report["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 4, "{report}");
    assert!(edges.iter().any(|edge| edge["url"] == "/photo"));
    for edge in edges {
        let expected = if edge["url"] == "/list" {
            "/list"
        } else {
            "/Birch"
        };
        assert_eq!(edge["route"], expected, "{edge}");
    }
    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--changed-file",
        "app/Birch/page.tsx",
        "--format",
        "json",
    ]);
    assert_eq!(plan["selected_tests"].as_array().unwrap().len(), 1);
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "specs/alias.spec.ts"
    );
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "playwright-navigation-unresolved"
                && warning["message"]
                    .as_str()
                    .unwrap()
                    .contains("partial.spec.ts")
        }),
        "{plan}"
    );
}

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
    assert!(paths.contains(&root.join("next.config.ts").as_path()));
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
