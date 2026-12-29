use super::{materialize, run_plan};

fn change_plan(case: &str, changed: &str) -> serde_json::Value {
    let fixture = materialize("../test-cases/playwright", case);
    let root = fixture.path().to_str().unwrap();
    run_plan(&[
        "tests",
        "plan", "playwright",
        "--full-suite-threshold=off",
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
    assert_eq!(routes.len(), 8);
    assert!(routes
        .iter()
        .any(|edge| edge["testFile"] == "integration/list.test.ts"));
    for edge in routes {
        if edge["testFile"] == "integration/past.test.ts" {
            assert_eq!(edge["route"], "/past");
            continue;
        }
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
        "plan", "playwright",
        "--full-suite-threshold=off",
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
        "plan", "playwright",
        "--full-suite-threshold=off",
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
fn integration_visits_do_not_depend_on_browser_redirects() {
    let fixture = materialize("../test-cases/playwright", "larch-mappings");
    let root = fixture.path().to_str().unwrap();
    let dependents = |changed: &str| {
        let report = run_plan(&[
            "dependents",
            "--root",
            root,
            changed,
            "--relationship",
            "route",
            "--format",
            "json",
        ]);
        report["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["path"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        dependents("next.config.ts"),
        ["specs/aliases.spec.ts", "specs/notes.spec.ts"]
    );
    assert_eq!(
        dependents("app/past/page.tsx"),
        ["integration/past.test.ts"]
    );
}

#[path = "mounted_visits.rs"]
mod mounted_visits;

#[test]
fn next_config_conditional_sources_keep_page_coverage_and_plans() {
    let case = "conditional-sources";
    let fixture = materialize("../test-cases/playwright", case);
    let root = fixture.path().to_str().unwrap();
    let coverage = run_plan(&["playwright", "check", "--root", root, "--json"]);
    assert_eq!(coverage["summary"]["coveredRoutes"], 5, "{coverage}");
    assert!(coverage["nextConfigWarnings"][0]
        .as_str()
        .unwrap()
        .contains("next.config.ts"));
    for (page, spec) in [
        ("redirect-has", "redirect-has"),
        ("redirect-missing", "redirect-missing"),
        ("rewrite-has", "rewrite-has"),
        ("rewrite-missing", "rewrite-missing"),
        ("posts/[id]", "posts-7"),
    ] {
        let changed = format!("app/{page}/page.tsx");
        let expected = format!("specs/{spec}.spec.ts");
        let route = coverage["routes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|route| route["file"] == changed)
            .unwrap();
        assert_eq!(route["tests"], serde_json::json!([expected]), "{route}");
        let plan = change_plan(case, &changed);
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            1,
            "{plan}"
        );
        assert_eq!(plan["selected_tests"][0]["test_file"], expected, "{plan}");
        assert_eq!(
            plan["selected_tests"][0]["reasons"][0]["via"],
            serde_json::json!(["route"]),
            "{plan}"
        );
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["type"] == "playwright-next-config-unreadable"
                    && w["file"] == "next.config.ts"),
            "{plan}"
        );
    }
}

#[test]
fn next_config_unresolved_static_sources_obey_routing_order() {
    let fixture = materialize("../test-cases/playwright", "unresolved-static-sources");
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "check", "--root", root, "--json"]);
    assert_eq!(report["summary"]["totalRoutes"], 1, "{report}");
    assert_eq!(report["routes"][0]["route"], "/local");
    assert_eq!(report["routes"][0]["covered"], true);
}

#[test]
fn next_config_one_redirect_does_not_hide_an_entire_dynamic_route() {
    let fixture = materialize("../test-cases/playwright", "unresolved-dynamic-source");
    let root = fixture.path().to_str().unwrap();
    let output = super::run(&["playwright", "check", "--root", root, "--json"]);
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["summary"]["uncoveredRoutes"], 1, "{report}");
    assert_eq!(report["routes"][0]["route"], "/posts/:id");
}

#[path = "next_config/aliases.rs"]
mod aliases;
