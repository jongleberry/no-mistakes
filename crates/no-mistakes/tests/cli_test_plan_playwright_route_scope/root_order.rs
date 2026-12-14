#[test]
fn playwright_opaque_project_spread_rejects_unknown_directory() {
    let root = fixture("playwright-opaque-project-spread");
    let output = run(&[
        "playwright",
        "tests",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(error.contains("Set a literal testDir"), "{error}");
    assert!(!error.contains("inline array"), "{error}");
}

#[test]
fn playwright_root_spread_replaces_stale_route_edges() {
    let name = "playwright-root-order";
    let edges = report_for(name, &["playwright", "edges"]);
    let graph = report_for(name, &["dependents", "app/orders/page.tsx"]);
    assert_eq!(edges["edges"], json!([]));
    assert_eq!(graph["files"], json!([]));
    let tests = report_for(name, &["playwright", "tests"]);
    insta::assert_snapshot!(
        "playwright_root_spread",
        serde_json::to_string_pretty(&json!({
            "tests": tests, "edges": edges, "graph": graph,
        }))
        .unwrap()
    );
}

#[test]
fn playwright_root_spread_preserves_indirect_project_options() {
    let fixture_name = "playwright-root-project-options";
    let selectors = report_for(fixture_name, &["dependents", "app/save.tsx"]);
    assert_eq!(selectors["files"][0]["path"], "desktop/home.spec.ts");
    assert_eq!(selectors["files"][0]["via"], json!(["selector"]));
    let graph = report_for(fixture_name, &["dependents", "app/orders/page.tsx"]);
    assert_eq!(graph["files"], json!([]));
    let plan = report_for(
        fixture_name,
        &[
            "tests",
            "plan",
            "playwright",
            "--changed-file",
            "desktop/home.spec.ts",
        ],
    );
    assert_eq!(
        plan["selected_tests"][0]["test_file"],
        "desktop/home.spec.ts"
    );
}

#[test]
fn playwright_opaque_matchers_keep_custom_extension_candidates() {
    let name = "playwright-root-opaque-pattern";
    let report = report_for(name, &["playwright", "edges"]);
    assert_eq!(report["edges"], json!([]));
    assert_eq!(report["possibleEdges"].as_array().unwrap().len(), 2);
    for edge in report["possibleEdges"].as_array().unwrap() {
        assert_eq!(edge["testFile"], "desktop/orders.pw.ts");
    }
    let related = report_for(name, &["playwright", "related", "app/orders/page.tsx"]);
    assert_eq!(related["tests"], json!(["desktop/orders.pw.ts"]));
    let tests = report_for(name, &["playwright", "tests"]);
    assert_eq!(tests["tests"][0]["file"], "desktop/orders.pw.ts");
    let root = fixture(name);
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
    insta::assert_snapshot!(
        "playwright_opaque_matchers",
        serde_json::to_string_pretty(&report).unwrap()
    );
    assert!(
        report["warnings"].to_string().contains("testMatch"),
        "{report}"
    );
}

#[test]
fn playwright_nested_matcher_uncertainty_keeps_runner_and_graph_candidates() {
    let name = "playwright-nested-opaque-pattern";
    let file = "desktop/orders.pw.ts";
    let plan = report_for(
        name,
        &["tests", "plan", "playwright", "--changed-file", file],
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], file, "{plan}");
    assert!(plan["warnings"].to_string().contains("testMatch"), "{plan}");
    let graph = report_for(name, &["dependents", "app/orders/page.tsx"]);
    assert_eq!(graph["files"][0]["path"], file, "{graph}");
}

#[test]
fn playwright_matcher_getters_warn_and_keep_candidates() {
    let file = "tests/orders.pw.ts";
    let plan = report_for(
        "playwright-matcher-getters",
        &["tests", "plan", "playwright", "--changed-file", file],
    );
    assert_eq!(plan["selected_tests"][0]["test_file"], file, "{plan}");
    for key in ["testMatch", "testIgnore"] {
        assert!(plan["warnings"].to_string().contains(key), "{plan}");
    }
}

#[test]
fn playwright_nested_fallback_keeps_confirmed_owner() {
    let file = "tests/desktop/login.spec.ts";
    let plan = report_for(
        "playwright-nested-owners",
        &["tests", "plan", "playwright", "--changed-file", file],
    );
    let targets = plan["execution_targets"].as_array().unwrap();
    assert_eq!(targets.len(), 2, "{plan}");
    for config in ["general.config.ts", "desktop.config.ts"] {
        assert!(
            targets
                .iter()
                .any(|target| { target["config"] == config && target["test_files"][0] == file }),
            "{plan}"
        );
    }
}

#[test]
fn playwright_mixed_owners_require_a_proven_nested_match() {
    for (file, confirmed) in [
        ("tests/desktop/login.spec.ts", true),
        ("tests/desktop/logout.spec.ts", false),
        ("tests/desktop/smoke/save.spec.ts", true),
        ("tests/desktop/smoke/helpers/save.spec.ts", false),
        ("tests/tablet/login.spec.ts", false),
    ] {
        let plan = report_for(
            "playwright-mixed-owners",
            &["tests", "plan", "playwright", "--changed-file", file],
        );
        let targets = plan["execution_targets"].as_array().unwrap();
        assert_eq!(targets.len(), if confirmed { 1 } else { 2 }, "{plan}");
        assert_eq!(
            targets
                .iter()
                .any(|target| target["config"] == "general.config.ts"),
            !confirmed,
            "{plan}"
        );
        assert_eq!(plan["fallback_triggered"], !confirmed, "{plan}");
    }
}

#[test]
fn playwright_sibling_certainty_is_specific_to_each_edge() {
    let name = "playwright-sibling-certainty";
    let root = fixture(name);
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--json",
    ]);
    let check: Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert_eq!(check["summary"]["coveredRoutes"], 1);
    assert_eq!(check["summary"]["coveredSelectors"], 1);
    assert_eq!(check["fetchApis"][0]["covered"], false);
    assert_eq!(
        check["fetchApis"][0]["possibleTests"],
        json!(["tests/returns.spec.ts"])
    );
    let report = report_for(name, &["playwright", "edges"]);
    insta::assert_snapshot!(
        "playwright_selection_edges",
        serde_json::to_string_pretty(&report).unwrap()
    );
}

#[test]
fn playwright_candidate_getters_report_both_locations_without_confirming_coverage() {
    let root = fixture("playwright-matcher-getters");
    let output = run(&[
        "playwright",
        "check",
        "--root",
        root.to_str().unwrap(),
        "--playwright-config",
        "inline.config.ts",
        "--json",
    ]);
    assert_eq!(output.status.code(), Some(1));
    let check: Value = serde_json::from_str(&stdout(&output)).unwrap();
    let warnings = check["warnings"].to_string();
    assert!(warnings.contains("inline.config.ts:5: Playwright testMatch"));
    assert!(warnings.contains("inline.config.ts:8: Playwright testIgnore"));
    for key in ["routes", "selectors"] {
        assert_eq!(check[key][0]["covered"], false);
        assert_eq!(
            check[key][0]["possibleTests"],
            json!(["tests/orders.pw.ts"])
        );
    }
}

#[test]
fn playwright_candidate_text_labels_edges_and_unconfirmed_rows() {
    let root = fixture("playwright-root-opaque-pattern");
    for (command, label) in [
        ("edges", "Possible match"),
        ("check", "Selection uncertain for"),
    ] {
        let output = run(&["playwright", command, "--root", root.to_str().unwrap()]);
        let text = stdout(&output);
        assert_eq!(text.matches(label).count(), 2, "{text}");
    }
}

#[test]
fn playwright_candidate_selector_preserves_dependencies_and_explicit_selection() {
    let name = "playwright-candidate-selector";
    let file = "tests/smoke/helpers/save.spec.ts";
    let graph = report_for(name, &["dependents", "app/save.tsx"]);
    assert_eq!(graph["files"][0]["path"], file, "{graph}");
    assert_eq!(graph["files"][0]["via"], json!(["selector"]));
    let inferred = report_for(name, &["playwright", "edges"]);
    assert_eq!(inferred["possibleEdges"][0]["testFile"], file, "{inferred}");
    let config = fixture(name).join("explicit.yml");
    let explicit = report_for(
        name,
        &["playwright", "edges", "--config", config.to_str().unwrap()],
    );
    assert_eq!(explicit["edges"][0]["testFile"], file, "{explicit}");
    assert!(explicit.get("possibleEdges").is_none());
}

#[test]
fn playwright_candidate_report_migration_preserves_the_same_spec() {
    let name = "playwright-root-opaque-pattern";
    let root = fixture(name);
    let config = ["--playwright-config", "confirmed.config.ts"];
    let possible = report_for(name, &["playwright", "edges"]);
    let confirmed = report_for(name, &["playwright", "edges", config[0], config[1]]);
    assert_eq!(possible["edges"], json!([]));
    assert_eq!(possible["possibleEdges"], confirmed["edges"]);
    assert!(confirmed.get("possibleEdges").is_none());

    let check = |args: &[&str]| {
        let mut command = vec![
            "playwright",
            "check",
            "--json",
            "--root",
            root.to_str().unwrap(),
        ];
        command.extend_from_slice(args);
        let output = run(&command);
        let report: Value = serde_json::from_str(&stdout(&output)).unwrap();
        (output.status.success(), report)
    };
    let (uncertain_success, uncertain) = check(&[]);
    let (known_success, known) = check(&config);
    assert!(!uncertain_success);
    assert!(known_success, "{known}");
    for field in ["routes", "selectors"] {
        let candidate = &uncertain[field][0];
        let selected = &known[field][0];
        assert_eq!(candidate["covered"], false);
        assert_eq!(candidate["tests"], json!([]));
        assert_eq!(candidate["possibleTests"], selected["tests"]);
        assert_eq!(selected["tests"], json!(["desktop/orders.pw.ts"]));
        assert_eq!(selected["covered"], true);
        assert!(selected.get("possibleTests").is_none());
    }
}

#[test]
fn playwright_wrapper_arguments_preserve_helper_parameters() {
    let root = fixture("playwright-wrapper-arguments");
    let mut messages = Vec::new();
    for (file, merge) in [
        ("playwright.config.ts", false),
        ("local.ts", false),
        ("other.ts", false),
        ("nested.ts", false),
        ("shadowed.cjs", false),
        ("reassigned.cjs", false),
        ("named.ts", true),
        ("alias.ts", true),
        ("namespace.ts", true),
        ("computed.ts", true),
        ("require.cjs", true),
        ("namespace.cjs", true),
        ("direct.cjs", true),
    ] {
        let output = run(&[
            "playwright",
            "tests",
            "--root",
            root.to_str().unwrap(),
            "--playwright-config",
            file,
            "--json",
        ]);
        let error = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{file}: {error}");
        assert!(output.stdout.is_empty());
        assert!(
            error.contains("cannot determine Playwright projects"),
            "{error}"
        );
        assert_eq!(
            error.contains("Combine them into one config object"),
            merge,
            "{error}"
        );
        assert_eq!(
            error.contains("Keep its arguments separate"),
            !merge,
            "{error}"
        );
        let (_, message) = error.split_once("cannot determine").unwrap();
        messages.push(format!("{file}: cannot determine{}", message.trim_end()));
    }
    insta::assert_snapshot!("playwright_wrapper_arguments", messages.join("\n"));
}

#[test]
fn playwright_explicit_config_selects_the_helpers_final_project() {
    let report = report_for(
        "playwright-wrapper-arguments",
        &["playwright", "check", "--playwright-config", "explicit.ts"],
    );
    assert_eq!(report["summary"]["coveredRoutes"], 1);
    assert_eq!(
        report["routes"][0]["tests"],
        json!(["browser/inbox.spec.ts"])
    );
}
