use super::{run, server_fixture, stdout};

#[test]
fn server_routes_scopes_autoload_warnings_to_affected_files() {
    let root = server_fixture("fastify-options");
    let root = root.to_str().unwrap();
    let query = |file| run(&["server", "--root", root, "--json", "routes", file]);
    let hidden = query("custom/private/index.ts");
    assert!(hidden.status.success());
    assert_eq!(stdout(&hidden).trim(), "[]");
    assert!(String::from_utf8_lossy(&hidden.stderr).contains("app.ts:7: Cannot resolve Fastify"));
    let visible = query("flat/harbor/index.ts");
    assert!(!String::from_utf8_lossy(&visible.stderr).contains("Fastify"));
}

#[test]
fn server_projections_warn_when_autoload_paths_are_unknown() {
    let root = server_fixture("fastify-review");
    for command in ["edges", "related", "contracts"] {
        let mut args = vec![
            "server",
            "--root",
            root.to_str().unwrap(),
            "--json",
            command,
        ];
        if command == "related" {
            args.push("/hours");
        }
        let output = run(&args);
        let warnings = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{command}: {warnings}");
        assert_eq!(
            warnings.matches("app.ts:5: Cannot resolve Fastify").count(),
            1,
            "{command}: {warnings}"
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap();
    }
}

#[test]
fn autoload_selectors_warn_only_for_possible_omissions() {
    let root = server_fixture("fastify-selectors");
    let hidden = root.join("hidden/orders.js");
    let unrelated = root.join("registry.js");
    for (selectors, warn) in [
        (vec![], true),
        (vec!["/orders"], true),
        (vec!["/private"], true),
        (vec!["registry.js", "/orders"], true),
        (vec!["hidden/orders.js"], true),
        (vec!["./hidden/orders.js"], true),
        (vec![hidden.to_str().unwrap()], true),
        (vec!["app.js"], true),
        (vec!["registry.js"], false),
        (vec!["./registry.js"], false),
        (vec![unrelated.to_str().unwrap()], false),
    ] {
        let mut args = vec![
            "server",
            "--root",
            root.to_str().unwrap(),
            "--json",
            "routes",
        ];
        args.extend(&selectors);
        let output = run(&args);
        let warnings = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{selectors:?}: {warnings}");
        assert_eq!(
            warnings.matches("Omitted files: hidden/orders.js").count(),
            usize::from(warn),
            "{selectors:?}: {warnings}"
        );
        assert!(!warnings.contains("registry.js:2"), "{warnings}");
        if selectors == ["/private"] {
            assert!(
                warnings.contains("index.js:7: Cannot resolve Fastify register"),
                "{warnings}"
            );
        }
        if selectors == ["/orders"] {
            assert_eq!(stdout(&output).trim(), "[]");
        }
    }
}

#[test]
fn autoload_callbacks_require_a_plugin_and_keep_computed_exports() {
    let root = server_fixture("fastify-selectors");
    for (filter, expected) in [
        ("registry.js", "/status"),
        ("routes/users.js", "/public/v1/users"),
        ("hidden/**", ""),
    ] {
        let output = run(&[
            "server",
            "--root",
            root.to_str().unwrap(),
            "--filter",
            filter,
            "--json",
            "routes",
        ]);
        let warnings = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{warnings}");
        let routes: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        if expected.is_empty() {
            assert!(routes.is_empty());
            assert!(
                warnings.contains("Omitted files: hidden/orders.js"),
                "{warnings}"
            );
        } else {
            assert_eq!(routes.len(), 1, "{filter}: {routes:?} {warnings}");
            assert_eq!(routes[0]["route"], expected);
            assert!(!warnings.contains("Fastify"), "{warnings}");
        }
    }
}

#[test]
fn nested_autoload_callbacks_keep_fastify_object_routes_and_diagnostics() {
    let root = server_fixture("fastify-selectors");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--filter",
        "routes/team/**",
        "--json",
        "routes",
    ]);
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{warnings}");
    let routes: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(routes.len(), 1, "{routes:?} {warnings}");
    assert_eq!(routes[0]["route"], "/team/v2/staff/members");
    assert!(
        warnings.contains("index.js:5: Cannot resolve Fastify route"),
        "{warnings}"
    );
    assert!(
        warnings.contains("index.js:7: Cannot resolve Fastify register"),
        "{warnings}"
    );
}

#[test]
fn url_filter_warns_for_an_unresolved_route_object() {
    let root = server_fixture("fastify-selectors");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
        "/computed",
    ]);
    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "[]");
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert!(
        warnings.contains("routes/team/index.js:5: Cannot resolve Fastify route method or URL"),
        "{warnings}"
    );
}

#[test]
fn autoload_graph_reports_missing_links_and_plans_possible_clients() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/fastify-unknown-graph/fixture");
    let root = root.to_str().unwrap();
    let query = |args: &[&str]| {
        let mut args = args.to_vec();
        args.extend(["--root", root, "--format", "json"]);
        let output = run(&args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{args:?}: {stderr}");
        let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        (result, stderr.into_owned())
    };
    let handler = "backend/routes/status.ts";
    for (command, file, kind) in [
        ("dependencies", "src/client.ts", "route"),
        ("dependencies", "src/helper.ts", "http"),
        ("dependents", handler, "route"),
        ("dependents", handler, "http"),
    ] {
        let (report, stderr) = query(&[command, file, "--relationship", kind]);
        assert_eq!(report["files"], serde_json::json!([]), "{report}");
        let diagnostics = report["diagnostics"].as_array().unwrap();
        assert_eq!(diagnostics.len(), 1, "{command} {kind}: {report}");
        assert_eq!(diagnostics[0]["kind"], "omitted-server-route");
        assert_eq!(diagnostics[0]["file"], "backend/app.ts");
        assert_eq!(diagnostics[0]["line"], 4);
        assert_eq!(diagnostics[0]["candidates"], serde_json::json!([handler]));
        assert!(
            stderr.contains("backend/app.ts:4: Cannot resolve Fastify"),
            "{stderr}"
        );
    }
    let (unrelated, _) = query(&["dependencies", "src/api.ts"]);
    assert_eq!(unrelated["diagnostics"], serde_json::json!([]));
    let (plan, _) = query(&["tests", "plan", "vitest", "--changed-file", handler]);
    assert_eq!(
        plan["selected_tests"][0]["test_file"], "src/client.test.ts",
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][1]["test_file"], "src/helper.test.ts",
        "{plan}"
    );
    assert_eq!(
        plan["selected_tests"][1]["reasons"][0]["path"][1],
        "src/helper.ts#read"
    );
    assert!(
        plan["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| warning["type"] == "omitted-server-route"
                && warning["file"] == "backend/app.ts"),
        "{plan}"
    );
    assert_eq!(plan["fallback_triggered"], false);
}
