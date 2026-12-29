use super::{materialize, run_plan};

#[test]
fn mounted_aliases_keep_uncertain_specs_without_claiming_page_edges() {
    let fixture = materialize("../test-cases/playwright", "quince-market");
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
        let mut selected: Vec<_> = plan["selected_tests"]
            .as_array()
            .unwrap()
            .iter()
            .map(|test| test["test_file"].as_str().unwrap())
            .collect();
        selected.sort_unstable();
        assert_eq!(
            selected,
            ["specs/absolute.spec.ts", "specs/mounted.spec.ts"],
            "{plan}"
        );
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["file"] == "specs/uncertain.spec.ts"
                    && w["type"] == "playwright-navigation-unresolved"),
            "{plan}"
        );
    }
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    assert!(
        report["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|edge| edge["testFile"] == "specs/absolute.spec.ts"
                && edge["url"] == "/market/fruit/42"),
        "{report}"
    );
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
    assert_eq!(coverage["summary"]["totalRoutes"], 3, "{coverage}");
    assert_eq!(coverage["summary"]["coveredRoutes"], 3, "{coverage}");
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

#[test]
fn standalone_edges_warn_when_a_capture_needs_a_second_hop() {
    let fixture = materialize("../test-cases/playwright", "quince-chain");
    let root = fixture.path().to_str().unwrap();
    let report = run_plan(&["playwright", "edges", "--root", root, "--json"]);
    assert!(report["edges"].as_array().unwrap().is_empty(), "{report}");
    assert!(report["nextConfigWarnings"][0]
        .as_str()
        .unwrap()
        .contains("next.config.ts"));
}

#[test]
fn unresolved_mount_tails_and_constraints_keep_filesystem_candidates() {
    for (case, changed, spec) in [
        (
            "quince-direct",
            "app/fruit/[id]/page.tsx",
            "specs/tail.spec.ts",
        ),
        (
            "quince-shadow",
            "app/lot/[id]/page.tsx",
            "specs/lot.spec.ts",
        ),
    ] {
        let plan = super::change_plan(case, changed);
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(
                    |warning| warning["type"] == "playwright-navigation-unresolved"
                        && warning["file"] == spec
                ),
            "{plan}"
        );
    }
}

#[test]
fn partial_chains_warn_about_downstream_pages_even_with_a_cycle() {
    let plan = super::change_plan("quince-chain", "app/fruit/[id]/page.tsx");
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["type"] == "playwright-navigation-unresolved"
                && w["file"] == "specs/partial.spec.ts"),
        "{plan}"
    );
}

#[test]
fn unreadable_sources_preserve_direct_visits_and_page_plans() {
    for entry in [
        "redirects",
        "beforeFiles",
        "afterFiles",
        "fallback",
        "constant",
        "last",
    ] {
        let case = format!("unreadable-entry/{entry}");
        let fixture = materialize("../test-cases/playwright", &case);
        let root = fixture.path().to_str().unwrap();
        let coverage = run_plan(&["playwright", "check", "--root", root, "--json"]);
        assert_eq!(
            coverage["summary"]["uncoveredRoutes"], 0,
            "{case}: {coverage}"
        );
        assert_eq!(
            coverage["routes"][0]["tests"],
            serde_json::json!(["specs/photo.spec.ts"]),
            "{case}: {coverage}"
        );
        assert!(
            coverage["nextConfigWarnings"][0]
                .as_str()
                .unwrap()
                .contains("next.config.ts"),
            "{case}: {coverage}"
        );

        let plan = super::change_plan(&case, "app/photo/[id]/page.tsx");
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            1,
            "{case}: {plan}"
        );
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "specs/photo.spec.ts",
            "{case}: {plan}"
        );
        assert!(
            plan["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["type"] == "playwright-next-config-unreadable"
                    && w["file"] == "next.config.ts"),
            "{case}: {plan}"
        );
    }
}

#[test]
fn unreadable_entries_on_either_side_keep_the_capture_in_config_plans() {
    for case in ["unreadable-entry/redirects", "unreadable-entry/last"] {
        let plan = super::change_plan(case, "next.config.ts");
        assert!(
            plan["selected_tests"]
                .as_array()
                .unwrap()
                .iter()
                .any(|test| test["test_file"] == "specs/old.spec.ts"),
            "{case}: {plan}"
        );
    }
}
