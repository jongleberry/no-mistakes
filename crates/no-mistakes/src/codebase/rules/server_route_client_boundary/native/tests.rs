use super::extract_native;
use std::path::Path;

#[test]
fn rust_dynamic_routes_and_client_builders_are_detected() {
    let source = r#"
use reqwest::*;
use axum::Router;
use actix_web::get as get;

#[actix_web::get(USERS_PATH)]
pub async fn handler() {}

pub fn build_router(path: &str) -> Router {
    let router = Router::new();
    router.route(path, axum::routing::get(handler))
}

pub async fn send_dynamic(url: &str) {
    let client: Client = Client::builder().build().unwrap();
    let other = "not-a-client";
    let _ = other;
    let _ = client.post(url).send().await;
    let _ = reqwest::Client::default().delete(url).send().await;
}
"#;
    let (facts, error) = extract_native(Path::new("routes/users.rs"), source);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![18, 19]);
}

#[test]
fn rust_unrelated_client_without_reqwest_import_is_ignored() {
    let source = r#"
use reqwest::Client as HttpClient;
pub struct Client;
impl Client {
    pub fn new() -> Self { Self }
    pub fn get(&self, _k: &str) {}
}
pub fn run(c: &Client) {
    let local: Client = Client::new();
    c.get("/api/users");
    local.get("/api/users");
}
"#;
    let (facts, error) = extract_native(Path::new("routes/cache.rs"), source);
    assert!(error.is_none());
    assert!(!facts.has_server_route_shape);
    assert!(facts.client_call_lines.is_empty());
}

#[test]
fn csharp_attributes_properties_and_factory_clients_are_detected() {
    let source = r#"
using System.Net.Http;
public class OrdersController {
    public HttpClient Client { get; set; }
    [HttpGet]
    public async Task Run(IHttpClientFactory factory, string url) {
        var created = factory.CreateClient("api");
        var other = "not-client";
        await created.GetAsync(url);
        await Client.PostAsync(url, null);
        await (new HttpClient()).DeleteAsync(url);
    }
}
"#;
    let (facts, error) = extract_native(Path::new("Routes/Orders.cs"), source);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![9, 10, 11]);
}

#[test]
fn swift_dynamic_routes_and_session_bindings_are_detected() {
    let source = r#"
import Foundation
import Vapor

func register(_ app: Application, session: URLSession, path: String, url: URL) async throws {
    let localSession = URLSession(configuration: .default)
    app.get(path) { _ in "ok" }
    _ = try await session.data(from: url)
    _ = try await localSession.bytes(from: url)
}
"#;
    let (facts, error) = extract_native(Path::new("Routes/Items.swift"), source);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![8, 9]);
}

#[test]
fn unknown_native_extension_returns_empty_facts() {
    let (facts, error) = extract_native(Path::new("README.md"), "hello");
    assert!(error.is_none());
    assert!(!facts.has_server_route_shape);
    assert!(facts.client_call_lines.is_empty());
}

#[test]
fn standalone_check_detects_native_boundary_violations() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/server-route-client-boundary/native"),
    );
    let config = crate::config::v2::load_v2_config(&root, Some(&root.join("default.yml")))
        .expect("load native boundary config");
    let findings = super::super::check(&root, &config).expect("standalone native boundary check");
    assert!(findings
        .iter()
        .any(|f| f.file == "rust-api/src/routes/client.rs"));
    assert!(findings
        .iter()
        .any(|f| f.file == "dotnet-api/Routes/OrdersClient.cs"));
    assert!(findings
        .iter()
        .any(|f| f.file == "swift-api/Sources/Api/Routes/ItemsClient.swift"));
}

#[test]
fn rust_parenthesized_and_unqualified_route_attr_are_detected() {
    let source = r#"
use actix_web::get;
use reqwest::Client;

#[get(PATH)]
fn handler() {}

async fn send(client: &Client, url: &str) {
    let _ = (&client).get(url).send().await;
    let _ = (client).post(url).send().await;
}
"#;
    let (facts, error) = extract_native(Path::new("routes/h.rs"), source);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![9, 10]);
}

#[test]
fn boundary_reuses_msbuild_between_scope_and_diagnostics() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/native")
        .canonicalize()
        .unwrap();
    let observer = crate::diagnostics::InvocationObserver::new(true);
    let _guard = crate::diagnostics::InvocationGuard::install(observer.clone());
    crate::ast::with_request_parse_cache(|| {
        crate::check_runner::run_all_with_evidence(
            root.clone(),
            Some(root.join("shared-evaluation.yml")),
            None,
            false,
            false,
        )
    })
    .unwrap();

    // One configured project, requested by discovery, native selection and diagnostics.
    let work = observer.snapshot().work;
    assert_eq!(work.get("msbuild.launches"), Some(&1));
    assert_eq!(work.get("msbuild.evaluations"), Some(&1));
    assert_eq!(work.get("msbuild.requests"), Some(&3));
}

#[test]
fn msbuild_failure_is_visible_with_static_results() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/native")
        .canonicalize()
        .unwrap();
    for (config, consumer) in [
        ("static-evaluation.yml", "dotnet"),
        ("filter-evaluation.yml", "dotnet-test-filter"),
    ] {
        let report = crate::check_runner::run_all_with_evidence(
            root.clone(),
            Some(root.join(config)),
            None,
            false,
            false,
        )
        .unwrap();
        assert_eq!(report.incomplete.len(), 1);
        let failure = &report.incomplete[0];
        assert_eq!(failure.consumer, consumer);
        assert!(failure.message.contains("Static.csproj"), "{failure:?}");
        assert!(failure.message.contains("static project analysis"));
        assert_eq!(report.has_blocking_incomplete(), consumer == "dotnet");
        assert_eq!(report.rules.is_empty(), consumer == "dotnet-test-filter");
    }
}
