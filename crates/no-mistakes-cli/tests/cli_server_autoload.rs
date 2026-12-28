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

#[test]
fn fastify_omissions_reach_url_graph_and_test_queries() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/fastify-omissions/fixture");
    let query = |args: &[&str]| {
        let mut command = args.to_vec();
        command.extend(["--root", root.to_str().unwrap()]);
        let output = run(&command);
        let warnings = String::from_utf8_lossy(&output.stderr).into_owned();
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        (output.status, value, warnings)
    };
    let handlers = [
        "backend/receiver.ts",
        "backend/dynamic/plugin.ts",
        "backend/routes/deferred-verb.ts",
        "backend/imported.ts",
        "backend/inline.ts",
        "backend/bound.ts",
        "backend/object.ts",
        "backend/verb.ts",
        "backend/plugin.ts",
        "backend/nested/status.ts",
        "backend/routes/indexed/loaded.ts",
        "backend/routes/opaque/maybe.ts",
        "backend/routes/deferred.ts",
        "backend/routes/direct.ts",
        "backend/routes/object.ts",
        "backend/routes/verb.ts",
        "backend/routes/wrapped.ts",
        "backend/routes/encapsulated.ts",
        "backend/routes/unknown.ts",
        "backend/routes/scope.ts",
    ];
    let (status, deps, _) = query(&[
        "dependencies",
        "src/client.ts",
        "--relationship",
        "route",
        "--format",
        "json",
    ]);
    assert!(status.success());
    assert_eq!(deps["files"], serde_json::json!([]));
    let candidates: std::collections::BTreeSet<_> = deps["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|d| d["candidates"].as_array().unwrap())
        .map(|v| v.as_str().unwrap())
        .collect();
    assert!(!candidates.contains("backend/routes/indexed/unused.ts"));
    assert!(!candidates.contains("backend/routes/disabled.ts"));
    for selector in [vec![], vec!["/status"]] {
        let mut args = vec!["server", "--json", "routes"];
        args.extend(selector);
        let (status, routes, warnings) = query(&args);
        assert!(status.success(), "{warnings}");
        assert_eq!(routes, serde_json::json!([]));
        for handler in handlers {
            assert!(warnings.contains(handler), "{handler}: {warnings}");
        }
    }
    for handler in handlers {
        assert!(candidates.contains(handler), "{handler}: {deps}");
        let (status, reverse, _) = query(&[
            "dependents",
            handler,
            "--relationship",
            "route",
            "--format",
            "json",
        ]);
        assert!(status.success());
        assert_eq!(reverse["files"], serde_json::json!([]));
        assert!(
            reverse["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["kind"] == "omitted-server-route"
                    && d["candidates"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|p| p == handler)),
            "{handler}: {reverse}"
        );
        let (status, plan, _) = query(&[
            "tests",
            "plan",
            "vitest",
            "--changed-file",
            handler,
            "--format",
            "json",
        ]);
        assert!(status.success());
        assert_eq!(
            plan["selected_tests"][0]["test_file"], "src/client.test.ts",
            "{handler}: {plan}"
        );
        assert_eq!(
            plan["warnings"][0]["type"], "omitted-server-route",
            "{handler}: {plan}"
        );
        assert_eq!(plan["fallback_triggered"], false);
    }
}

#[test]
fn imported_plugins_keep_outer_and_encapsulated_prefixes() {
    let root = server_fixture("fastify-imported");
    for (filter, expected) in [
        (
            "**/*.ts",
            vec!["/api/health", "/api/private/orders", "/public/status"],
        ),
        ("child.ts", vec!["/api/private/orders"]),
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
        assert!(!warnings.contains("Fastify"), "{warnings}");
        let routes: Vec<serde_json::Value> = serde_json::from_slice(&output.stdout).unwrap();
        let mut paths: Vec<_> = routes
            .iter()
            .map(|r| r["route"].as_str().unwrap())
            .collect();
        paths.sort_unstable();
        assert_eq!(paths, expected);
    }
}

#[test]
fn registration_warnings_distinguish_external_plugins_from_possible_local_routes() {
    for (case, gap, selected, definite) in [
        ("default", false, false, false),
        ("named", false, false, false),
        ("namespace", false, false, false),
        ("require", false, false, false),
        ("dynamic", false, false, false),
        ("wrapped", false, false, false),
        ("workspace", true, true, false),
        ("relative", true, true, false),
        ("alias", true, true, false),
        ("unknown", true, true, false),
        ("literal-inside", false, true, true),
        ("literal-outside", false, true, true),
        ("runtime-inside", true, true, false),
        ("runtime-outside", true, false, false),
    ] {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../test-cases/codebase-analysis/fastify-registration-{case}/fixture"
        ));
        let query = |args: &[&str]| {
            let mut args = args.to_vec();
            args.extend(["--root", root.to_str().unwrap(), "--format", "json"]);
            let output = run(&args);
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(output.status.success(), "{case}: {stderr}");
            let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            (result, stderr.into_owned())
        };
        let (routes, warnings) = query(&["server", "routes"]);
        assert_eq!(
            warnings.contains("Cannot resolve Fastify"),
            !definite,
            "{case}: {warnings}"
        );
        assert!(
            routes
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r["route"] == "/hours"),
            "{case}"
        );
        let changed = if case.ends_with("inside") {
            "backend/server/routes/harbor/index.ts"
        } else if case.ends_with("outside") {
            "backend/routes/harbor/index.ts"
        } else {
            "backend/server/app.ts"
        };
        let (deps, _) = query(&["dependencies", "src/client.ts", "--relationship", "route"]);
        assert_eq!(
            deps["files"].as_array().unwrap().len(),
            usize::from(definite),
            "{case}: {deps}"
        );
        if definite {
            assert_eq!(deps["files"][0]["path"], changed);
        }
        assert_eq!(
            deps["diagnostics"].as_array().unwrap().len(),
            usize::from(gap),
            "{case}: {deps}"
        );
        if gap {
            assert_eq!(deps["diagnostics"][0]["kind"], "omitted-server-route");
            let candidates: Vec<_> = selected.then_some(changed).into_iter().collect();
            assert_eq!(
                deps["diagnostics"][0]["candidates"],
                serde_json::json!(candidates)
            );
        }
        let (plan, _) = query(&["tests", "plan", "vitest", "--changed-file", changed]);
        assert_eq!(
            plan["selected_tests"].as_array().unwrap().len(),
            usize::from(selected),
            "{case}: {plan}"
        );
        assert_eq!(
            plan["warnings"][0]["type"] == "omitted-server-route",
            gap,
            "{case}: {plan}"
        );
    }
}

#[test]
fn unknown_autoload_warns_for_url_without_candidates() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/fastify-registration-runtime-outside/fixture");
    for filters in [
        vec!["/harbor/boats"],
        vec!["/harbor/boats", "src/client.ts"],
    ] {
        let mut args = vec![
            "server",
            "--root",
            root.to_str().unwrap(),
            "--json",
            "routes",
        ];
        args.extend(filters);
        let result = run(&args);
        assert!(result.status.success());
        assert_eq!(stdout(&result).trim(), "[]");
        assert!(String::from_utf8_lossy(&result.stderr).contains("Cannot resolve Fastify autoload"));
    }
    let result = run(&[
        "dependents",
        "backend/routes/harbor/index.ts",
        "--relationship",
        "route",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
    ]);
    assert!(result.status.success());
    let report: serde_json::Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["files"], serde_json::json!([]));
    let gap = &report["diagnostics"][0];
    assert_eq!(gap["kind"], "omitted-server-route");
    assert_eq!(gap["candidates"], serde_json::json!([]));
}
