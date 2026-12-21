use serde_json::Value;
use std::path::PathBuf;
use std::process::{Command, Output};

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_no-mistakes"))
}

fn fixture_root() -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/native-http-evidence"),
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

fn normalize(path: &str) -> String {
    path.replace('\\', "/")
}

#[test]
fn native_http_evidence_routes_are_typed_and_swift_is_opt_in() {
    let root = fixture_root();
    let root_str = root.to_str().unwrap();

    let opt_in = run(&["server", "--root", root_str, "--format", "json", "routes"]);
    assert!(
        opt_in.status.success(),
        "{}",
        String::from_utf8_lossy(&opt_in.stderr)
    );
    let routes: Vec<Value> = serde_json::from_str(&stdout(&opt_in)).unwrap();

    let has_route = |file_suffix: &str, method: &str, path: &str| {
        routes.iter().any(|r| {
            r["file"]
                .as_str()
                .is_some_and(|f| normalize(f).ends_with(file_suffix))
                && r["method"] == method
                && r["route"] == path
                && r["line"].as_u64().is_some_and(|line| line > 0)
        })
    };

    assert!(!routes.iter().any(|route| route["route"] == "/unrelated"));
    for (file, verb, path) in [
        ("OrdersController.cs", "GET", "/legacy/orders"),
        ("OrdersController.cs", "DELETE", "/legacy"),
        ("OrdersController.cs", "DELETE", "/api/v1"),
        ("routes.rs", "GET", "/factory"),
        ("routes.go", "GET", "/internal/late"),
        ("routes.go", "*", "/recognized"),
        ("Program.cs", "GET", "/api/v1/extra"),
        ("Program.cs", "GET", "/named"),
        ("Program.cs", "POST", "/callback"),
        ("Program.cs", "GET", "/block"),
        ("Program.cs", "GET", "/tagged/list"),
        ("Program.cs", "PUT", "/assigned"),
        ("routes.go", "GET", "/separate"),
        ("routes.go", "POST", "/wrapped"),
        ("routes.go", "GET", "/api/v1/grouped"),
        ("routes.go", "CONNECT", "/tunnel"),
        ("routes.go", "TRACE", "/trace"),
        ("routes.go", "GET", "/api/v1/net-head"),
        ("routes.go", "GET", "/api/v1/chi-get-only"),
        ("routes.rs", "GET", "/api/v1/axum-head"),
        ("routes.rs", "GET", "/prefix/local"),
        ("routes.rs", "GET", "/inline"),
        ("OrdersController.cs", "GET", "/api/items"),
        ("OrdersController.cs", "POST", "/absolute"),
    ] {
        assert!(has_route(file, verb, path), "{path}: {routes:?}");
    }
    for path in [
        "/extra",
        "/late",
        "/orders",
        "/grouped",
        "/local",
        "/unused",
        "/discarded",
        "/internal/separate",
        "/api",
    ] {
        assert!(
            !routes.iter().any(|r| r["route"] == path),
            "{path}: {routes:?}"
        );
    }
    assert!(
        has_route(
            "Packages/App/Sources/Server/Routes.swift",
            "POST",
            "/api/v1/orders"
        ),
        "{routes:?}"
    );
    assert!(
        has_route(
            "Packages/App/Sources/Server/Routes.swift",
            "GET",
            "/api/v1/orders"
        ),
        "{routes:?}"
    );
    assert!(
        has_route("Services/Api/Program.cs", "POST", "/api/v1/orders"),
        "{routes:?}"
    );
    assert!(
        has_route("Services/Api/OrdersController.cs", "GET", "/api/v1/orders"),
        "{routes:?}"
    );
    assert!(
        has_route("crates/api/src/routes.rs", "POST", "/api/v1/orders"),
        "{routes:?}"
    );
    assert!(
        has_route("crates/api/src/routes.rs", "GET", "/api/v1/health"),
        "{routes:?}"
    );
    assert!(
        has_route("crates/api/src/routes.rs", "GET", "/api/v1/items"),
        "{routes:?}"
    );
    assert!(
        has_route("go-service/routes.go", "POST", "/api/v1/orders"),
        "{routes:?}"
    );
    assert!(
        has_route("go-service/routes.go", "GET", "/api/v1/orders"),
        "{routes:?}"
    );
    assert!(
        has_route("go-service/routes.go", "GET", "/internal/ping"),
        "{routes:?}"
    );
    assert!(
        has_route("go-service/routes_conflict.go", "POST", "/api/v1/orders"),
        "{routes:?}"
    );

    for bad in [
        "/ignored",
        "/ignored-unknown",
        "/ignored-client",
        "/ignored-fake",
    ] {
        assert!(
            routes
                .iter()
                .all(|r| !r["route"].as_str().unwrap_or("").contains(bad)),
            "unexpected negative route {bad}: {routes:?}"
        );
    }

    let opt_out_root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/native-http-evidence-swift-opt-out"),
    );
    let opt_out = run(&[
        "server",
        "--root",
        opt_out_root.to_str().unwrap(),
        "--format",
        "json",
        "routes",
    ]);
    assert!(
        opt_out.status.success(),
        "{}",
        String::from_utf8_lossy(&opt_out.stderr)
    );
    let opt_out_routes: Vec<Value> = serde_json::from_str(&stdout(&opt_out)).unwrap();
    assert!(
        opt_out_routes
            .iter()
            .all(|r| !r["file"].as_str().unwrap_or("").ends_with(".swift")),
        "Swift routes must stay opt-in: {opt_out_routes:?}"
    );
}

#[test]
fn native_http_evidence_edges_obey_verbs_conflicts_and_split_relationships() {
    let root = fixture_root();
    let root_str = root.to_str().unwrap();

    let edges_out = run(&["server", "--root", root_str, "--format", "json", "edges"]);
    assert!(
        edges_out.status.success(),
        "{}",
        String::from_utf8_lossy(&edges_out.stderr)
    );
    let edges: Vec<Value> = serde_json::from_str(&stdout(&edges_out)).unwrap();

    let has_call = |from: &str, to: &str| {
        edges.iter().any(|e| {
            e["kind"] == "client-call"
                && e["from"].as_str().is_some_and(|f| normalize(f) == from)
                && e["to"] == to
        })
    };

    assert!(
        has_call(
            "Packages/App/Sources/Client/ApiClient.swift",
            "/api/v1/orders"
        ),
        "{edges:?}"
    );
    assert!(
        has_call("Services/Client/Client.cs", "/api/v1/orders"),
        "{edges:?}"
    );
    assert!(
        has_call("crates/api/src/client.rs", "/api/v1/health"),
        "{edges:?}"
    );
    assert!(
        has_call("crates/api/src/client.rs", "/api/v1/orders"),
        "{edges:?}"
    );
    assert!(
        has_call("go-service/client.go", "/api/v1/orders"),
        "{edges:?}"
    );
    assert!(
        has_call("go-service/client.go", "/internal/ping"),
        "{edges:?}"
    );
    assert!(
        !has_call("crates/api/src/client.rs", "/api/v1/items"),
        "external host must not match: {edges:?}"
    );
    // Wrong-verb-only client calls must never produce edges.
    for path in [
        "/api/v1/orders",
        "/tunnel",
        "/trace",
        "/api/v1/chi-get-only",
    ] {
        assert!(
            !has_call("go-service/wrong_verb_client.go", path),
            "wrong verb must not match {path}: {edges:?}"
        );
    }
    // HEAD matches GET only for frameworks that automatically serve HEAD for GET.
    assert!(
        has_call("go-service/head_client.go", "/api/v1/net-head"),
        "net/http GET serves HEAD: {edges:?}"
    );
    assert!(
        has_call("crates/api/src/head_client.rs", "/api/v1/axum-head"),
        "axum GET serves HEAD: {edges:?}"
    );
    assert!(
        !has_call("crates/api/src/head_client.rs", "/api/v1/health"),
        "actix GET does not auto-serve HEAD: {edges:?}"
    );
    assert!(
        has_call(
            "Packages/App/Sources/Client/HeadClient.swift",
            "/api/v1/orders"
        ),
        "Vapor GET serves HEAD: {edges:?}"
    );
    assert!(
        !has_call("Services/Client/HeadClient.cs", "/named"),
        "ASP.NET Core MapGet does not auto-serve HEAD: {edges:?}"
    );

    // Conflicting Go mounts on POST /api/v1/orders must both link deterministically.
    for target in ["go-service/routes.go", "go-service/routes_conflict.go"] {
        let deps_out = run(&[
            "dependents",
            target,
            "--root",
            root_str,
            "--relationship",
            "http",
            "--format",
            "json",
        ]);
        assert!(
            deps_out.status.success(),
            "{}",
            String::from_utf8_lossy(&deps_out.stderr)
        );
        let deps: Value = serde_json::from_str(&stdout(&deps_out)).unwrap();
        let files: Vec<String> = deps["files"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|f| f["path"].as_str().map(normalize))
            .collect();
        assert!(
            files.iter().any(|p| p == "go-service/client.go"),
            "{target}: {files:?}"
        );
        assert!(
            files.iter().all(|p| p != "go-service/wrong_verb_client.go"),
            "wrong-verb client must not be an HTTP dependent of {target}: {files:?}"
        );
    }

    // Route relationship stays split from HTTP calls.
    let items_out = run(&[
        "dependents",
        "Packages/App/Sources/Server/Routes.swift",
        "--root",
        root_str,
        "--relationship",
        "route",
        "--format",
        "json",
    ]);
    assert!(
        items_out.status.success(),
        "{}",
        String::from_utf8_lossy(&items_out.stderr)
    );
    let route_deps: Value = serde_json::from_str(&stdout(&items_out)).unwrap();
    let route_files: Vec<String> = route_deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["path"].as_str().map(normalize))
        .collect();
    assert!(
        route_files
            .iter()
            .all(|p| p != "Packages/App/Sources/Client/ApiClient.swift"),
        "route relationship must stay split from http calls: {route_files:?}"
    );
    // Dedicated Swift wrong-verb and external-host controls produce no client-call or http edges.
    for excluded in [
        "Packages/App/Sources/Client/WrongVerbClient.swift",
        "Packages/App/Sources/Client/ExternalHostClient.swift",
    ] {
        assert!(
            !has_call(excluded, "/api/v1/orders"),
            "excluded Swift client must not emit client-call: {excluded}: {edges:?}"
        );
    }
    let http_deps_out = run(&[
        "dependents",
        "Packages/App/Sources/Server/Routes.swift",
        "--root",
        root_str,
        "--relationship",
        "http",
        "--format",
        "json",
    ]);
    assert!(
        http_deps_out.status.success(),
        "{}",
        String::from_utf8_lossy(&http_deps_out.stderr)
    );
    let http_deps: Value = serde_json::from_str(&stdout(&http_deps_out)).unwrap();
    let http_files: Vec<String> = http_deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["path"].as_str().map(normalize))
        .collect();
    assert!(
        http_files
            .iter()
            .any(|p| p == "Packages/App/Sources/Client/ApiClient.swift"),
        "{http_files:?}"
    );
    for excluded in [
        "Packages/App/Sources/Client/WrongVerbClient.swift",
        "Packages/App/Sources/Client/ExternalHostClient.swift",
    ] {
        assert!(
            http_files.iter().all(|p| p != excluded),
            "excluded Swift client must not be an HTTP dependent: {excluded}: {http_files:?}"
        );
    }
}

#[test]
fn native_http_boundaries_verify_aspnet_limits() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/native-http-boundaries"),
    );
    let out = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--format",
        "json",
        "routes",
    ]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let routes: Vec<Value> = serde_json::from_str(&stdout(&out)).unwrap();
    let has_route = |file: &str, method: &str, path: &str| {
        routes.iter().any(|r| {
            r["file"].as_str().is_some_and(|f| normalize(f) == file)
                && r["method"] == method
                && r["route"] == path
        })
    };
    for (file, method, path) in [
        ("Api/Program.cs", "GET", "/named-handler"),
        ("Api/Program.cs", "GET", "/helper-fallback"),
        ("Api/Program.cs", "GET", "/api/v1/same-file"),
        ("Api/CrossFileHelper.cs", "GET", "/cross-file"),
        ("Api/OrdersController.cs", "GET", "/api/orders"),
    ] {
        assert!(
            has_route(file, method, path),
            "missing {file} {method} {path}: {routes:?}"
        );
    }
    for path in ["/direct-dynamic", "/inline-lambda", "/api/v1/cross-file"] {
        assert!(
            routes.iter().all(|r| r["route"] != path),
            "unexpected route {path}: {routes:?}"
        );
    }
    assert!(
        !has_route("Api/OrdersController.cs", "POST", "/api/orders"),
        "named-only verb arg must not inherit [Route]: {routes:?}"
    );
}
