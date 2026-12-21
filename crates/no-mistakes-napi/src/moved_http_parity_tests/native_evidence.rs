use serde_json::Value;
use std::path::PathBuf;

fn repo_fixture(rel: &str) -> PathBuf {
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    no_mistakes::codebase::ts_resolver::normalize_path(&repo.join(rel))
}

fn slash(path: &str) -> String {
    no_mistakes_invocation::RepoPath::slash_portable_display(std::path::Path::new(path))
}

#[test]
fn native_http_evidence_routes_edges_and_dependents_match_napi() {
    let root = repo_fixture("test-cases/codebase-analysis/native-http-evidence");
    let routes: Vec<Value> = serde_json::from_str(
        &crate::server_route_list_json_impl(serde_json::json!({ "root": &root })).unwrap(),
    )
    .unwrap();
    assert!(routes.iter().any(|r| {
        r["file"]
            .as_str()
            .is_some_and(|f| slash(f) == "Packages/App/Sources/Server/Routes.swift")
            && r["method"] == "POST"
            && r["route"] == "/api/v1/orders"
    }));

    let opt_out_root =
        repo_fixture("test-cases/codebase-analysis/native-http-evidence-swift-opt-out");
    let opt_out: Vec<Value> = serde_json::from_str(
        &crate::server_route_list_json_impl(serde_json::json!({
            "root": &opt_out_root,
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(opt_out
        .iter()
        .all(|r| !r["file"].as_str().unwrap_or("").ends_with(".swift")));

    let edges: Vec<Value> = serde_json::from_str(
        &crate::server_route_edges_json_impl(serde_json::json!({ "root": &root })).unwrap(),
    )
    .unwrap();
    assert!(edges.iter().any(|e| {
        e["kind"] == "client-call"
            && e["from"]
                .as_str()
                .is_some_and(|f| slash(f) == "go-service/client.go")
            && e["to"] == "/internal/ping"
    }));

    let deps: Value = serde_json::from_str(
        &crate::dependents_json_impl(serde_json::json!({
            "root": &root,
            "files": ["go-service/routes_conflict.go"],
            "relationships": ["http"]
        }))
        .unwrap(),
    )
    .unwrap();
    assert!(deps["files"].as_array().unwrap().iter().any(|f| {
        f["path"]
            .as_str()
            .is_some_and(|p| slash(p) == "go-service/client.go")
    }));
    for excluded in [
        "Packages/App/Sources/Client/WrongVerbClient.swift",
        "Packages/App/Sources/Client/ExternalHostClient.swift",
    ] {
        assert!(edges.iter().all(|e| {
            !(e["kind"] == "client-call"
                && e["from"].as_str().is_some_and(|f| slash(f) == excluded))
        }));
    }

    let boundaries = repo_fixture("test-cases/codebase-analysis/native-http-boundaries");
    let b_routes: Vec<Value> = serde_json::from_str(
        &crate::server_route_list_json_impl(serde_json::json!({ "root": &boundaries })).unwrap(),
    )
    .unwrap();
    let has_b = |file: &str, method: &str, path: &str| {
        b_routes.iter().any(|r| {
            r["file"].as_str().is_some_and(|f| slash(f) == file)
                && r["method"] == method
                && r["route"] == path
        })
    };
    assert!(has_b("Api/Program.cs", "GET", "/helper-fallback"));
    assert!(has_b("Api/Program.cs", "GET", "/api/v1/same-file"));
    assert!(has_b("Api/CrossFileHelper.cs", "GET", "/cross-file"));
    assert!(has_b("Api/OrdersController.cs", "GET", "/api/orders"));
    assert!(b_routes.iter().all(|r| r["route"] != "/direct-dynamic"));
    assert!(b_routes.iter().all(|r| r["route"] != "/inline-lambda"));
    assert!(b_routes.iter().all(|r| r["route"] != "/api/v1/cross-file"));
    assert!(!has_b("Api/OrdersController.cs", "POST", "/api/orders"));

    let swift_gaps = repo_fixture("test-cases/codebase-analysis/swift-graph-gaps/fixture");
    let swift_deps: Value = serde_json::from_str(
        &crate::dependencies_json_impl(serde_json::json!({
            "root": &swift_gaps,
            "files": ["Sources/App/App.swift"],
            "relationships": ["swift"]
        }))
        .unwrap(),
    )
    .unwrap();
    let swift_paths: Vec<String> = swift_deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["path"].as_str().map(slash))
        .collect();
    assert!(swift_paths.iter().any(|p| p == "Package@swift-6.0.swift"));
    assert!(swift_paths.iter().any(|p| p == "Sources/CLib/shim.swift"));

    let dotnet_gaps = repo_fixture("test-cases/codebase-analysis/dotnet-graph-gaps/fixture");
    let dotnet_deps: Value = serde_json::from_str(
        &crate::dependents_json_impl(serde_json::json!({
            "root": &dotnet_gaps,
            "files": ["Directory.Build.props"],
            "relationships": ["dotnet"]
        }))
        .unwrap(),
    )
    .unwrap();
    let dotnet_paths: Vec<String> = dotnet_deps["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|f| f["path"].as_str().map(slash))
        .collect();
    assert!(dotnet_paths.iter().any(|p| p == "src/App/App.csproj"));
    assert!(dotnet_paths
        .iter()
        .all(|p| p != "src/NoProps/NoProps.csproj"));
}
