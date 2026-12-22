macro_rules! fixture {
    ($file:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../test-cases/rules/server-route-client-boundary/native-shadow/",
            $file
        ))
    };
}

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
using Microsoft.AspNetCore.Mvc;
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
    assert_eq!(facts.client_call_lines, vec![10, 11, 12]);
}
#[test]
fn csharp_unknown_factory_return_does_not_hide_behind_shadowing() {
    let source = r#"
using System.Net.Http;
public class CustomService {
    private readonly HttpClient _http;
    public CustomService(HttpClient http) => _http = http;

    [HttpGet]
    [Custom.HttpPost]
    public async Task Run(CustomFactory factory, CustomStore _http, CustomRouter router, string url) {
        var notClient = factory.CreateClient("api");
        await notClient.GetAsync(url);
        await _http.GetAsync(url);
        router.MapGet(url, () => "ok");
    }
}
"#;
    let (facts, error) = extract_native(Path::new("Routes/Custom.cs"), source);
    assert_eq!(error.as_deref(), Some("unresolved C# HTTP client at line 11"));
    assert!(!facts.has_server_route_shape);
    assert!(facts.client_call_lines.is_empty());
}
#[test]
fn csharp_accepts_aspnet_route_groups_builders_and_controller_bases() {
    let minimal = r#"
public static class Endpoints {
    public static void Setup(IHttpClientFactory f, string path, string url) {
        var builder = WebApplication.CreateBuilder();
        var app = builder.Build();
        var api = app.MapGroup("/api").WithTags("v1");
        api.MapMethods(path, new[] { "GET" }, () => "ok");
        WebApplication.Create().MapGet(path, () => "ok");
        var f2 = f;
        _ = (f2).CreateClient("x").GetAsync(url);
        Action<UnrelatedStore> shadow = _http => { _ = _http.GetAsync(url); };
        Action<HttpClient> typed = (HttpClient c) => { _ = c.GetAsync(url); };
    }
}
"#;
    let (facts, error) = extract_native(Path::new("Routes/Endpoints.cs"), minimal);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![10, 12]);

    let controller = r#"
using Mvc = Microsoft.AspNetCore.Mvc;
[ApiController]
public class AttrController {
    [HttpHead]
    public void Check() {}
}
public class BaseController : ControllerBase {
    [HttpDelete]
    public void Remove() {}
}
public class AliasedController {
    [Mvc.HttpPatch]
    public void Update() {}
}
"#;
    let (facts, error) = extract_native(Path::new("Routes/Controllers.cs"), controller);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
}
#[test]
fn rust_router_parameters_and_block_shadowing_are_precise() {
    let source = r#"
use actix_web::web;
use reqwest::Client;

pub struct Registry;
impl Registry {
    pub fn configure(cfg: &mut web::ServiceConfig, path: &str) {
        cfg.route(path, web::get().to(|| async { "ok" }));
    }
}

pub async fn run(client: &Client, url: &str) {
    {
        let client = CustomCache;
        client.get(url);
    }
    let _ = client.get(url).send().await;
}
"#;
    let (facts, error) = extract_native(Path::new("routes/param.rs"), source);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![17]);

    let unrelated = r#"
pub struct Router;
impl Router { pub fn route(&self, _p: &str) {} }
pub fn mount(router: &Router, path: &str) { router.route(path); }
"#;
    let (facts, error) = extract_native(Path::new("routes/custom.rs"), unrelated);
    assert!(error.is_none());
    assert!(!facts.has_server_route_shape);
}
#[test]
fn swift_property_ast_and_inner_shadowing_are_precise() {
    let source = r#"
import Foundation

final class Service {
    let session: URLSession = .shared

    func ignored(url: URL) {
        let label = "URLSession"
        let routerText = "Router(fake)"
        let config = URLSessionConfiguration.default
        _ = label.data(from: url)
        _ = config.data(from: url)
        _ = routerText.get(url)
    }

    func paramShadow(session: FakeCache, url: URL) {
        _ = session.data(from: url)
    }

    func innerShadow(maybe: FakeCache?, url: URL) async throws {
        if let session = maybe {
            _ = session.data(from: url)
        }
        if true {
            let session = FakeCache()
            _ = session.data(from: url)
        }
        _ = try await self.session.data(from: url)
    }
}
"#;
    let (facts, error) = extract_native(Path::new("Routes/Service.swift"), source);
    assert_eq!(error.as_deref(), Some("unresolved Swift HTTP client at line 12"));
    assert!(!facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![28]);

    let grouped = r#"
import Foundation
import Vapor

func setup(app: Application, session: URLSession, path: String, url: URL) async throws {
    let group = app.grouped("v2")
    let localApp = Application()
    let copy = session
    group.get(path) { _ in "ok" }
    localApp.post(path) { _ in "ok" }
    _ = try await (copy).data(from: url)
}
"#;
    let (facts, error) = extract_native(Path::new("Routes/Grouped.swift"), grouped);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![11]);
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

fn check_fixture(name: &str) -> (std::path::PathBuf, Vec<super::super::RuleFinding>) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/server-route-client-boundary").join(name),
    );
    let config = crate::config::v2::load_v2_config(&root, Some(&root.join("default.yml"))).unwrap();
    let findings = super::super::check(&root, &config).unwrap();
    (root, findings)
}
#[test]
fn standalone_check_detects_native_boundary_violations() {
    let (_, findings) = check_fixture("native");
    for path in ["rust-api/src/routes/client.rs", "dotnet-api/Routes/OrdersClient.cs",
                 "swift-api/Sources/Api/Routes/ItemsClient.swift"] {
        assert!(findings.iter().any(|f| f.file == path), "{path}");
    }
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
fn imported_factory_route_reports_unresolved_receiver() {
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../test-cases/rules/server-route-client-boundary/factory/Routes/Items.cs"
    ));
    let (facts, error) = extract_native(Path::new("Items.cs"), source);
    assert!(!facts.has_server_route_shape);
    assert_eq!(
        error.as_deref(),
        Some("unresolved C# route receiver 'app' at line 4")
    );
}
#[test]
fn explicit_client_members_survive_parameter_shadowing() {
    for (path, source, expected) in [
        ("Service.cs", fixture!("Service.cs"), vec![8, 9, 10]),
        ("Service.swift", fixture!("Service.swift"), vec![7]),
    ] {
        let (facts, error) = extract_native(Path::new(path), source);
        assert_eq!(error, None, "{path}");
        assert_eq!(facts.client_call_lines, expected, "{path}");
    }
}
#[test]
fn qualified_factory_route_reports_unresolved_receiver() {
    let source = fixture!("Factory.cs");
    let (facts, error) = extract_native(Path::new("Factory.cs"), source);
    assert!(!facts.has_server_route_shape);
    assert_eq!(error.as_deref(), Some("unresolved C# route receiver 'app' at line 2"));
}
#[test]
fn explicit_route_members_survive_parameter_shadowing() {
    for (path, source) in [
        ("Router.cs", fixture!("Router.cs")),
        ("Builder.cs", fixture!("Builder.cs")),
        ("Router.swift", fixture!("Router.swift")),
    ] {
        let (facts, error) = extract_native(Path::new(path), source);
        assert_eq!(error, None, "{path}");
        assert!(facts.has_server_route_shape, "{path}");
    }
}
#[test]
fn swift_branch_and_global_sessions() {
    let source = fixture!("Branches.swift");
    let (facts, error) = extract_native(Path::new("Branches.swift"), source);
    assert!(error.is_none());
    assert!(!facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![7, 13, 15]);
}
#[test]
fn csharp_endpoint_and_static_clients() {
    let source = fixture!("Endpoints.cs");
    let (facts, error) = extract_native(Path::new("Endpoints.cs"), source);
    assert_eq!(error.as_deref(), Some("unresolved C# HTTP client at line 10"));
    assert!(facts.has_server_route_shape);
    assert_eq!(facts.client_call_lines, vec![5, 6, 9]);
}
#[test]
fn shared_methods_without_client_evidence_stay_quiet() {
    for (source, expected) in [(fixture!("Unknown.cs"), true), (fixture!("Direct.cs"), false)] {
        let (facts, error) = extract_native(Path::new("Call.cs"), source);
        assert_eq!(error.is_some(), expected);
        assert!(facts.client_call_lines.is_empty());
    }
}
#[test]
fn csharp_parenthesized_endpoint_callback() {
    let source = fixture!("Callback.cs");
    let (facts, error) = extract_native(Path::new("Callback.cs"), source);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
}
#[test]
fn application_builder_endpoint_callback() {
    let source = fixture!("Startup.cs");
    let (facts, error) = extract_native(Path::new("Startup.cs"), source);
    assert!(error.is_none());
    assert!(facts.has_server_route_shape);
}

#[test]
fn global_mvc_import_only_enables_routes_in_its_project() {
    let (_, findings) = check_fixture("global");
    assert_eq!(findings.len(), 3, "{findings:?}");
    assert!(findings[1].message.contains("unresolved"));
    assert_eq!(findings[0].file, "Api/Routes/Handler.cs");
}

#[test]
fn native_route_receivers_require_evidence() {
    for (file, source, expected) in [
        ("Assigned.cs", fixture!("Assigned.cs"), true),
        ("Inline.cs", fixture!("Inline.cs"), true),
        ("Unproven.cs", fixture!("Unproven.cs"), false),
        ("Generic.swift", fixture!("Generic.swift"), true),
    ] {
        let (facts, error) = extract_native(Path::new(file), source);
        assert_eq!(error.is_none(), expected, "{file}: {error:?}");
        assert_eq!(facts.has_server_route_shape, expected, "{file}");
    }
    for (file, source, expected) in [
        ("Clean.cs", fixture!("Clean.cs"), vec![]),
        ("Reported.cs", fixture!("Reported.cs"), vec![5]),
    ] {
        let (facts, error) = extract_native(Path::new(file), source);
        assert_eq!(error, None, "{file}");
        assert!(facts.has_server_route_shape);
        assert_eq!(facts.client_call_lines, expected);
    }
    let (facts, error) = extract_native(Path::new("Convention.cs"), fixture!("Convention.cs"));
    assert!(error.is_some_and(|e| e.contains("unresolved C# route receiver")));
    assert!(!facts.has_server_route_shape);
}

#[test]
fn typed_client_parameters_in_route_folders() {
    let (_, findings) = check_fixture("native-shadow/clients");
    let mut files: Vec<_> = findings.iter().map(|finding| finding.file.as_str()).collect();
    files.sort_unstable();
    assert_eq!(files, ["dotnet-api/Routes/Items.cs", "rust-api/src/routes/client.rs"]);
}

#[test]
fn external_receivers_and_project_imports() {
    let (root, findings) = check_fixture("receivers");
    let mut files: Vec<_> = findings.iter().map(|f| f.file.as_str()).collect();
    files.sort_unstable();
    assert_eq!(files, [
        "Api/Chained.cs", "Api/Custom.cs", "Api/Inherited.cs", "Api/Nested.cs", "Api/Partial.cs",
        "Api/Property.cs", "Api/Router.cs", "Other/Controller.cs", "Other/Controller.cs", "Project/Controller.cs", "Props/Controller.cs",
        "Swift/Sources/Api/Choice.swift", "Swift/Sources/Api/Closure.swift",
        "Swift/Sources/Api/Fallback.swift", "Swift/Sources/Api/Init.swift", "Swift/Sources/Api/Unknown.swift",
    ]);
    for name in ["Choice", "Closure", "Fallback", "Init", "Unknown"] {
        let file = root.join(format!("Swift/Sources/Api/{name}.swift"));
        let source = std::fs::read_to_string(&file).unwrap();
        let (facts, error) = extract_native(&file, &source);
        assert!(facts.has_server_route_shape, "{name}: {error:?}");
        if name == "Unknown" {
            assert!(facts.client_call_lines.is_empty());
            assert_eq!(error.as_deref(), Some("unresolved Swift HTTP client at line 7"));
        } else {
            assert_eq!(error, None, "{name}");
            assert_eq!(facts.client_call_lines, [7], "{name}");
        }
    }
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

#[test]
fn common_method_names_need_request_evidence() {
    let (_, findings) = check_fixture("receiver-types");
    for (path, count) in [("Api/Owners.cs", 7), ("Api/Chains.cs", 6), ("Api/Inline.cs", 3),
        ("Swift/Sources/Api/Chains.swift", 7), ("Rust/src/routes.rs", 4)] {
        assert_eq!(findings.iter().filter(|f| f.file == path).count(), count, "{path}");
    }
    assert_eq!(findings.len(), 27, "{findings:?}");
    let (_, findings) = check_fixture("ordinary");
    assert_eq!(findings.len(), 8, "{findings:?}");
    assert!(findings.iter().all(|f| f.file.to_lowercase().contains("/client.")));
}

#[test]
fn qualified_owners_and_factory_results() {
    let (_, findings) = check_fixture("factory-owners");
    for (file, count) in [("Api/Factories.cs", 8), ("Api/External.cs", 6), ("Api/Owners.cs", 6),
                          ("Swift/Sources/Api/Owners.swift", 3)] {
        assert_eq!(findings.iter().filter(|f| f.file == file).count(), count, "{file}: {findings:?}");
    }
    assert_eq!(findings.len(), 23, "{findings:?}");
}
