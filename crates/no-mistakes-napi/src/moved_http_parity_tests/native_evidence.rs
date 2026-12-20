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

#[test]
fn native_http_evidence_routes_edges_and_dependents_match_napi() {
    let root = repo_fixture("test-cases/codebase-analysis/native-http-evidence");
    let routes: Vec<Value> = serde_json::from_str(
        &crate::server_route_list_json_impl(serde_json::json!({ "root": &root })).unwrap(),
    )
    .unwrap();
    assert!(routes.iter().any(|r| {
        r["file"].as_str().unwrap_or("").replace('\\', "/")
            == "Packages/App/Sources/Server/Routes.swift"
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
            && e["from"].as_str().unwrap_or("").replace('\\', "/") == "go-service/client.go"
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
        f["path"].as_str().unwrap_or("").replace('\\', "/") == "go-service/client.go"
    }));
}
