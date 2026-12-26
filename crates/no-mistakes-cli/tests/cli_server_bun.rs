use std::path::PathBuf;
use std::process::{Command, Output};

fn server_fixture(name: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/server-ast-routes")
            .join(name)
            .join("fixture"),
    )
}

fn run(args: &[&str]) -> Output {
    Command::new(PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes")))
        .args(args)
        .output()
        .expect("no-mistakes should run")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout should be utf8")
}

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
        4,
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
        ("all", "/api/const-health", "bun"),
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
    let const_dep = run(&[
        "dependents",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "src/const-key-server.ts",
    ]);
    assert!(const_dep.status.success());
    let const_files =
        serde_json::from_str::<serde_json::Value>(&stdout(&const_dep)).unwrap()["files"].clone();
    assert!(const_files.as_array().unwrap().iter().any(|i| {
        i["path"] == "src/const-key-client.ts" && i["via"] == serde_json::json!(["http"])
    }));
    let mut_dep = run(&[
        "dependents",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "src/mutable-key-server.ts",
    ]);
    assert!(mut_dep.status.success());
    assert!(
        serde_json::from_str::<serde_json::Value>(&stdout(&mut_dep)).unwrap()["files"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let shadowed_dep = run(&[
        "dependents",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "src/shadowed-key-server.ts",
    ]);
    assert!(shadowed_dep.status.success());
    assert!(
        serde_json::from_str::<serde_json::Value>(&stdout(&shadowed_dep)).unwrap()["files"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn bun_serve_reports_shadowed_destructured_and_rest_param_route_keys() {
    let root = server_fixture("bun");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
        "src/shadowed-key-server.ts",
    ]);
    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "[]");
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        warnings.matches("Unanalyzable Bun.serve route key").count(),
        2,
        "{warnings}"
    );
    assert!(
        warnings.contains("src/shadowed-key-server.ts:6:"),
        "{warnings}"
    );
    assert!(
        warnings.contains("src/shadowed-key-server.ts:14:"),
        "{warnings}"
    );
}

#[test]
fn bun_serve_reports_only_selected_dynamic_route_keys() {
    let root = server_fixture("bun");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
        "src/dynamic.ts",
    ]);
    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "[]");
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert!(
        warnings.contains("src/dynamic.ts:4: Unanalyzable Bun.serve"),
        "{warnings}"
    );
    assert!(!warnings.contains("src/server.ts:"), "{warnings}");
}
