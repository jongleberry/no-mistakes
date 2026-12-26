use super::{materialize, run_plan};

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
    let warning = plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["type"] == "playwright-navigation-unresolved")
        .unwrap();
    assert!(warning["message"]
        .as_str()
        .unwrap()
        .contains("possible.spec.ts"));
    let coverage = run_plan(&["playwright", "check", "--root", root, "--json"]);
    assert_eq!(coverage["summary"]["totalRoutes"], 3);
    assert_eq!(coverage["summary"]["coveredRoutes"], 3);
}

#[test]
fn next_config_change_selects_alias_visits_only() {
    for (name, selected) in [
        ("photo-config", "specs/navigation.spec.ts"),
        ("photo-phases", "specs/aliases.spec.ts"),
    ] {
        let fixture = materialize("../test-cases/playwright", name);
        let root = fixture.path().to_str().unwrap();
        let config = if name == "photo-config" {
            "next.config.ts"
        } else {
            "next.config.js"
        };
        let plan = run_plan(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root,
            "--changed-file",
            config,
            "--format",
            "json",
        ]);
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            1,
            "{plan}"
        );
        assert_eq!(plan["selected_tests"][0]["test_file"], selected);
        assert!(plan.get("unaccounted_changed_files").is_none());
        let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
        let edges = report["edges"].as_array().unwrap();
        let expected = if name == "photo-config" {
            assert!(report.get("nextConfigWarnings").is_none());
            vec!["/old", "/alias"]
        } else {
            assert!(report["nextConfigWarnings"][0]
                .as_str()
                .unwrap()
                .contains(config));
            assert!(
                plan["warnings"].as_array().unwrap().iter().any(
                    |w| w["file"] == config && w["type"] == "playwright-next-config-unreadable"
                ),
                "{plan}"
            );
            assert!(!edges.iter().any(|edge| edge["url"] == "/maybe"));
            vec!["/old", "/feed", "/last", "/photo/8", "/photo/9"]
        };
        for url in expected {
            assert!(
                edges
                    .iter()
                    .any(|edge| edge["url"] == url && edge["route"] == "/photo/:id"),
                "{url}: {report}"
            );
        }
    }
}

#[test]
fn unread_config_warns_in_text_reports() {
    let fixture = materialize("../test-cases/playwright", "photo-phases");
    let root = fixture.path().to_str().unwrap();
    let output = super::run(&["playwright", "tests", "--root", root]);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("next.config.js"), "{stderr}");
}

#[test]
fn next_config_redirect_to_a_handler_selects_the_login_spec() {
    let fixture = materialize("../test-cases/playwright", "larch-endpoint");
    let root = fixture.path().to_str().unwrap();
    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--changed-file",
        "next.config.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "specs/login.spec.ts",
        "{plan}"
    );
}

#[test]
fn unresolved_after_files_preserves_the_static_page() {
    let fixture = materialize("../test-cases/playwright", "photo-unresolved");
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    assert_eq!(report["edges"][0]["route"], "/feed", "{report}");
    assert!(report["nextConfigWarnings"][0]
        .as_str()
        .unwrap()
        .contains("next.config.ts"));
}

#[test]
fn partial_alias_warns_without_selecting_a_spec_on_config_change() {
    let fixture = materialize("../test-cases/playwright", "larch-case");
    let root = fixture.path().to_str().unwrap();
    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--changed-file",
        "next.config.ts",
        "--format",
        "json",
    ]);
    assert_eq!(
        plan["selected_tests"].as_array().unwrap().len(),
        1,
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "specs/alias.spec.ts"
    );
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(
                |warning| warning["type"] == "playwright-navigation-unresolved"
                    && warning["file"] == "specs/partial.spec.ts"
            ),
        "{plan}"
    );
}

#[test]
fn mounted_aliases_keep_uncertain_specs_without_claiming_page_edges() {
    let fixture = materialize("../test-cases/playwright", "quince-market");
    let root = fixture.path().to_str().unwrap();
    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--changed-file",
        "next.config.ts",
        "--format",
        "json",
    ]);
    let mut selected: Vec<_> = plan["selected_tests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|test| test["test_file"].as_str().unwrap())
        .collect();
    selected.sort_unstable();
    assert_eq!(
        selected,
        [
            "specs/fruit.spec.ts",
            "specs/mounted.spec.ts",
            "specs/outside.spec.ts",
            "specs/remote.spec.ts",
            "specs/unproven.spec.ts"
        ],
        "{plan}"
    );
    assert!(plan["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| warning["type"] == "playwright-next-config-unreadable"));
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    let edges = report["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 3, "{report}");
    for url in ["/market/stall", "/market/old/42", "/outside/9"] {
        assert!(
            edges
                .iter()
                .any(|edge| edge["url"] == url && edge["route"] == "/fruit/:id"),
            "{report}"
        );
    }
}

#[test]
fn direct_page_visits_require_the_whole_next_mount() {
    let fixture = materialize("../test-cases/playwright", "quince-direct");
    let root = fixture.path().to_str().unwrap();
    for changed in ["app/fruit/[id]/page.tsx", "next.config.ts"] {
        let plan = run_plan(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root,
            "--changed-file",
            changed,
            "--format",
            "json",
        ]);
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            1,
            "{plan}"
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"],
            "specs/mounted.spec.ts"
        );
    }
}

#[test]
fn unknown_middle_segment_preserves_a_config_candidate() {
    let fixture = materialize("../test-cases/playwright", "quince-partial");
    let root = fixture.path().to_str().unwrap();
    let plan = run_plan(&[
        "tests",
        "plan",
        "playwright",
        "--root",
        root,
        "--changed-file",
        "next.config.ts",
        "--format",
        "json",
    ]);
    assert!(
        plan["warnings"].as_array().unwrap().iter().any(|warning| {
            warning["type"] == "playwright-navigation-unresolved"
                && warning["file"] == "specs/partial.spec.ts"
        }),
        "{plan}"
    );
}

#[test]
fn mounted_redirects_exclude_only_fully_shadowed_pages() {
    let fixture = materialize("../test-cases/playwright", "quince-shadow");
    let root = fixture.path().to_str().unwrap();
    let coverage = run_plan(&["playwright", "check", "--root", root, "--json"]);
    assert_eq!(coverage["summary"]["totalRoutes"], 2, "{coverage}");
    assert!(coverage["routes"]
        .as_array()
        .unwrap()
        .iter()
        .any(|route| route["route"] == "/lot/:id"));
    for name in ["quince-shadow", "quince-partial"] {
        let fixture = materialize("../test-cases/playwright", name);
        let root = fixture.path().to_str().unwrap();
        let plan = run_plan(&[
            "tests",
            "plan",
            "playwright",
            "--root",
            root,
            "--changed-file",
            "app/fruit/[id]/page.tsx",
            "--format",
            "json",
        ]);
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|warning| warning["type"] == "playwright-navigation-unresolved"),
            "{plan}"
        );
    }
}
