use super::super::SwiftFileFacts;
use tree_sitter::Parser;

fn collect(source: &str, file: &mut SwiftFileFacts) {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .unwrap();
    super::collect(&parser.parse(source, None).unwrap(), source, file);
}

#[test]
fn swift_http_lexical_gate_covers_supported_route_and_client_forms() {
    assert!(super::may_have_facts(
        "app.on(.DELETE, \"orders\", use: deleteOrder)"
    ));
    assert!(super::may_have_facts(
        "let url = URL(string: \"/api/ping\")!"
    ));
    assert!(super::may_have_facts("client.delete(\"/api/orders\")"));
    assert!(super::may_have_facts("client.get?(\"/api/orders\")"));
    assert!(super::may_have_facts("Endpoint(path: \"/api/ping\")"));
    assert!(super::may_have_facts("client\n  .post (\"/api/orders\")"));
    assert!(!super::may_have_facts("struct Plain { let value = 1 }"));
    assert!(!super::may_have_facts(
        &crate::codebase::rules::swift_code_mask("let text = \"client.post('/hidden')\"")
    ));
}

#[test]
fn swift_routes_extract_grouped_closures_and_helpers() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/native-http-evidence/Packages/App/Sources/Server/Routes.swift"
    ));
    let mut file = SwiftFileFacts::default();
    collect(source, &mut file);
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .unwrap();
    let tree = parser.parse(source, None).unwrap();
    let summary: Vec<_> = file
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.path.as_str(), r.handler.as_str()))
        .collect();
    assert!(
        summary
            .iter()
            .any(|(m, p, _)| *m == "POST" && *p == "/api/v1/orders")
            && summary
                .iter()
                .any(|(m, p, _)| *m == "GET" && *p == "/api/v1/orders"),
        "routes={summary:?}\nsexp={}",
        tree.root_node().to_sexp()
    );
    assert!(
        summary.iter().all(|(_, p, _)| !p.contains("ignored")),
        "negative routes leaked: {summary:?}"
    );
}

#[test]
fn swift_on_routes_and_client_urls_extract_methods_and_paths() {
    let source = r#"
import Vapor
func routes(_ app: Application) {
    app.on(.DELETE, "orders", use: deleteOrder)
    app.on(method: .PATCH, "items", use: patchItem)
}
func call(_ client: Client) {
    let url = URL(string: "/api/ping")!
    var req = URLRequest(url: url)
    req.httpMethod = "PUT"
    URLSession.shared.dataTask(with: req).resume()
    client.delete("/api/orders")
    client.get?("/api/optional")
    client.patch("/api/orders")
    _ = URL(string: "/api/direct")
    _ = URLRequest(url: URL(string: "/api/inline")!)
}
"#;
    let mut file = SwiftFileFacts::default();
    collect(source, &mut file);
    assert!(
        file.routes
            .iter()
            .any(|r| r.method == "DELETE" && r.path == "/orders"),
        "{:?}",
        file.routes
    );
    assert!(
        file.routes
            .iter()
            .any(|r| r.method == "PATCH" && r.path == "/items"),
        "{:?}",
        file.routes
    );
    assert!(
        file.http_call_facts
            .iter()
            .any(|c| c.method == "PUT" && c.path == "/api/ping"),
        "{:?}",
        file.http_call_facts
    );
    assert!(
        file.http_call_facts
            .iter()
            .any(|c| c.method == "DELETE" && c.path == "/api/orders"),
        "{:?}",
        file.http_call_facts
    );
    assert!(
        file.http_call_facts
            .iter()
            .any(|c| c.method == "PATCH" && c.path == "/api/orders"),
        "{:?}",
        file.http_call_facts
    );
    assert!(
        file.http_call_facts
            .iter()
            .any(|c| c.method == "GET" && c.path == "/api/optional"),
        "{:?}",
        file.http_call_facts
    );
}

#[test]
fn swift_generic_endpoint_initializer_extracts_endpoint_paths() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/codebase-analysis/swift-test-plan/fixture/swift-clients/core/Sources/ExampleAPI/Endpoint.swift"
    ));
    let mut file = SwiftFileFacts::default();
    collect(source, &mut file);
    assert_eq!(
        file.endpoint_paths,
        vec![
            "/api/v1/feeds/posts/*".to_string(),
            "/api/v1/feeds/rss_feed_items/*".to_string(),
        ]
    );
}

#[test]
fn request_names_are_local_to_each_function() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/lang-frontends/http-client-boundaries/fixture/scoped.swift.txt"
    ));
    let mut file = SwiftFileFacts::default();
    collect(source, &mut file);
    let calls = &file.http_call_facts;
    for (path, method) in [
        ("/replacement", "GET"),
        ("/inline", "GET"),
        ("/one", "POST"),
        ("/two", "GET"),
        ("/branched", "POST"),
        ("/branched", "PUT"),
        ("/maybe-delete", "GET"),
        ("/maybe-delete", "DELETE"),
        ("/switched", "HEAD"),
        ("/switched", "OPTIONS"),
        ("/repeated", "POST"),
        ("/repeated", "PATCH"),
    ] {
        assert!(
            calls.iter().any(|c| c.path == path && c.method == method),
            "missing {method} {path}: {calls:?}"
        );
    }
    assert!(
        !calls
            .iter()
            .any(|c| c.path == "/branched" && c.method == "GET"),
        "if/else overwrite must not keep GET: {calls:?}"
    );
    assert!(
        !calls.iter().any(|c| c.path == "/unsent"),
        "unsent request must not emit: {calls:?}"
    );
}
