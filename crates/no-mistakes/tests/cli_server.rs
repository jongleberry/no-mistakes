use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn server_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/server-ast-routes")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(bin())
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

#[test]
fn server_routes_json_lists_routes() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json
        .as_array()
        .unwrap()
        .iter()
        .any(|r| { r["route"].as_str().unwrap_or("").contains("/api/v1/users") }));
    let search = json
        .as_array()
        .unwrap()
        .iter()
        .find(|route| route["route"] == "/api/v1/search")
        .expect("search route should be extracted");
    assert_eq!(search["queryParams"], serde_json::json!(["page", "term"]));
    let shapes = json
        .as_array()
        .unwrap()
        .iter()
        .find(|route| route["route"] == "/api/v1/query-shapes")
        .expect("query shape fixture route should be extracted");
    let params = shapes["queryParams"].as_array().unwrap();
    for param in [
        "array",
        "aliasValue",
        "call",
        "calls",
        "conditional",
        "elseBranch",
        "finallyBlock",
        "first",
        "forBody",
        "object",
        "switchOn",
        "tryBlock",
        "url",
        "whileLoop",
    ] {
        assert!(
            params.iter().any(|value| value == param),
            "missing query param {param}: {params:?}"
        );
    }
    assert!(
        !params
            .iter()
            .any(|value| value == "alias" || value == "ignored"),
        "non-query aliases should not be extracted: {params:?}"
    );
}

#[test]
fn server_contracts_reports_client_query_mismatches() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "contracts",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json["routes"].as_array().unwrap().iter().any(|route| {
        route["route"] == "/api/v1/search"
            && route["queryParams"] == serde_json::json!(["page", "term"])
    }));
    assert!(json["mismatches"]
        .as_array()
        .unwrap()
        .iter()
        .any(|mismatch| {
            mismatch["matchedRoute"] == "/api/v1/search"
                && mismatch["missingParams"] == serde_json::json!(["unused"])
        }));
}

#[test]
fn server_edges_and_contracts_match_omitted_optional_parameters() {
    let root = server_fixture("optional-parameters");
    let root = root.to_str().unwrap();
    let report = |command| {
        let output = run(&["server", "--root", root, "--json", command]);
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_str::<serde_json::Value>(&stdout(&output)).unwrap()
    };
    let result = serde_json::json!({
        "routes": report("routes"),
        "edges": report("edges"),
        "contracts": report("contracts"),
    });
    insta::assert_snapshot!(
        "server_optional_parameters",
        serde_json::to_string_pretty(&result).unwrap()
    );
}

#[test]
fn server_contracts_public_api_reports_client_query_mismatches() {
    let root = server_fixture("express");
    let route_report = no_mistakes::server_routes::analyze_project(&root, None, &[])
        .expect("route report should analyze");
    let filters = vec!["backend/api/**".to_string()];
    let report =
        no_mistakes::server_routes::analyze_contracts(&root, None, &route_report, &filters)
            .expect("contracts should analyze");

    assert!(report.routes.iter().any(|route| {
        route.route == "/api/v1/search" && route.query_params == ["page", "term"]
    }));
    assert!(report.mismatches.iter().any(|mismatch| {
        mismatch.matched_route == "/api/v1/search" && mismatch.missing_params == ["unused"]
    }));
}

#[test]
fn server_contracts_public_api_falls_back_for_implicit_invalid_tsconfig() {
    let root = server_fixture("invalid-tsconfig");
    let route_report = no_mistakes::server_routes::analyze_project(&root, None, &[])
        .expect("route report should analyze");
    let report = no_mistakes::server_routes::analyze_contracts(&root, None, &route_report, &[])
        .expect("contracts should fall back to an empty tsconfig");

    assert!(report.routes.iter().any(|route| route.route == "/health"));
}

#[test]
fn server_contracts_supports_all_render_formats() {
    let root = server_fixture("express");
    for format in ["human", "md", "paths", "yml"] {
        let output = run(&[
            "server",
            "--root",
            root.to_str().unwrap(),
            "--format",
            format,
            "contracts",
        ]);

        assert!(
            output.status.success(),
            "{format} stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = stdout(&output);
        assert!(!stdout.is_empty(), "{format} should render contracts");
    }
}

#[test]
fn server_edges_human_shows_edges() {
    let root = server_fixture("express");
    let output = run(&["server", "--root", root.to_str().unwrap(), "edges"]);

    assert!(output.status.success());
    assert!(!stdout(&output).is_empty());
}

#[test]
fn server_related_json_shows_edges() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "related",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json.as_array().is_some());
}

#[test]
fn server_routes_human_format() {
    let root = server_fixture("express");
    let output = run(&["server", "--root", root.to_str().unwrap(), "routes"]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("/api/v1/users"));
}

#[test]
fn server_routes_with_file_filter() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "routes",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
    assert!(stdout(&output).contains("/api/v1/users"));
}

#[test]
fn server_edges_json_format() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "edges",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json.as_array().is_some());
}

#[test]
fn server_edges_with_root_filter() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "edges",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
}

#[test]
fn server_related_human_format() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "related",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
}

#[test]
fn server_routes_json_with_file_filter() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(!json.as_array().unwrap().is_empty());
}

#[test]
fn server_edges_json_with_root_filter() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "edges",
        "backend/api/users.ts",
    ]);

    assert!(output.status.success());
    let json: serde_json::Value = serde_json::from_str(&stdout(&output)).unwrap();
    assert!(json.as_array().is_some());
}

#[test]
fn server_related_direction_deps() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "related",
        "backend/api/users.ts",
        "--direction",
        "deps",
    ]);

    assert!(output.status.success());
}

#[test]
fn server_related_direction_dependents() {
    let root = server_fixture("express");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "related",
        "backend/api/users.ts",
        "--direction",
        "dependents",
    ]);

    assert!(output.status.success());
}

#[test]
fn server_relative_root_is_resolved() {
    let output = Command::new(bin())
        .current_dir(
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .canonicalize()
                .unwrap(),
        )
        .args([
            "server",
            "--root",
            "test-cases/server-ast-routes/express/fixture",
            "routes",
        ])
        .output()
        .expect("no-mistakes should run");

    assert!(output.status.success());
}

#[test]
fn server_routes_preserves_acyclic_paths_through_cyclic_shared_mounts() {
    let root = server_fixture("cyclic-shared-mounts");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
    ]);

    assert!(output.status.success());
    let routes: Vec<serde_json::Value> = serde_json::from_str(&stdout(&output)).unwrap();
    let paths: Vec<_> = routes
        .iter()
        .filter_map(|route| route["route"].as_str())
        .collect();
    assert!(
        paths.contains(&"/z/y/x/a/leaf"),
        "expected /z/y/x/a/leaf in {paths:?}"
    );
    assert!(
        paths.contains(&"/z/a/leaf"),
        "expected /z/a/leaf in {paths:?}"
    );
}

#[path = "cli_server_bun.rs"]
mod bun;

#[test]
fn server_routes_bun_serve_json_edges_and_http_static_paths() {
    let root = server_fixture("bun");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
    ]);
    assert!(output.status.success());
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        warnings.matches("Unanalyzable Bun.serve route key").count(),
        2,
        "{warnings}"
    );
    assert!(warnings.contains("src/server.ts:26:"), "{warnings}");
    let routes: Vec<serde_json::Value> = serde_json::from_str(&stdout(&output)).unwrap();
    let paths: Vec<_> = routes
        .iter()
        .map(|r| {
            (
                r["method"].as_str().unwrap(),
                r["route"].as_str().unwrap(),
                r["framework"].as_str().unwrap(),
            )
        })
        .collect();
    for expected in [
        ("all", "/api/health", "bun"),
        ("all", "/api/users/*", "bun"),
        ("get", "/api/orders", "bun"),
        ("post", "/api/orders", "bun"),
        ("all", "/api/files/*", "bun"),
        ("all", "/api/status", "bun"),
        ("all", "/api/ready", "bun"),
        ("all", "/api/metrics", "bun"),
        ("all", "/api/ping", "bun"),
    ] {
        assert!(
            paths.contains(&expected),
            "missing {expected:?} in {paths:?}"
        );
    }
    assert!(!paths
        .iter()
        .any(|(_, p, _)| p.contains("shadowed") || p.contains("disabled")));
    let orders = routes
        .iter()
        .find(|r| r["method"] == "get" && r["route"] == "/api/orders")
        .expect("GET /api/orders");
    assert_eq!(orders["queryParams"], serde_json::json!(["status"]));

    let edges_out = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "edges",
    ]);
    assert!(edges_out.status.success());
    let edges: Vec<serde_json::Value> = serde_json::from_str(&stdout(&edges_out)).unwrap();
    assert!(edges.iter().any(|e| {
        e["from"] == "src/server.ts" && e["to"] == "/api/health" && e["kind"] == "server-route"
    }));
    assert!(edges.iter().any(|e| {
        e["from"] == "src/imported-serve.ts"
            && e["to"] == "/api/metrics"
            && e["kind"] == "server-route"
    }));
    let contracts_out = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "contracts",
    ]);
    assert!(contracts_out.status.success());
    let dep_out = run(&[
        "dependents",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "src/server.ts",
    ]);
    assert!(dep_out.status.success());
    let deps: serde_json::Value = serde_json::from_str(&stdout(&dep_out)).unwrap();
    let list = deps["files"].as_array().expect("dependents files list");
    assert!(
        list.iter()
            .any(|item| item["path"] == "src/client.ts"
                && item["via"] == serde_json::json!(["http"])),
        "expected http-route-static-paths edge from src/client.ts to src/server.ts: {deps}"
    );
}
