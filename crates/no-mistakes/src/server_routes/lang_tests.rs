use crate::codebase::lang_frontends::LangFileFacts;
use crate::server_routes::{analyze_project, prepare_analysis};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn lang_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/lang-frontends")
        .join(name)
}

fn ts_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/server-ast-routes")
        .join(name)
        .join("fixture")
}

fn codebase_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis")
        .join(name)
        .join("fixture")
}

#[test]
fn missing_config_does_not_add_language_routes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/analysis-dataset/source-store");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.routes.is_empty());
}

#[test]
fn language_packages_do_not_change_typescript_routes() {
    let root = ts_fixture("express");
    let off = analyze_project(&root, None, &[]).unwrap();
    let prepared = prepare_analysis(&root, None).unwrap();
    let on = crate::server_routes::analyze_project_with_prepared(&prepared, &[]).unwrap();
    assert_eq!(off.routes, on.routes);
    assert_eq!(off.edges, on.edges);
}

#[test]
fn go_http_fixture_lists_literal_routes() {
    let report = analyze_project(&lang_fixture("go-http"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/health" && route.file.ends_with("routes.go")));
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.from.ends_with("routes.go") && edge.to == "/health"));
    assert!(report
        .routes
        .iter()
        .all(|route| !route.file.ends_with("computed.go")));
    assert!(report
        .routes
        .iter()
        .all(|route| route.route != "/from-test"));
}

#[test]
fn go_http_filter_excludes_route_file() {
    let report = analyze_project(&lang_fixture("go-http"), None, &["computed.go".into()]).unwrap();
    assert!(report.routes.iter().all(|route| route.route != "/health"));
}

#[test]
fn server_route_globs_exclude_language_route_files() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-queues-lang/go-http-glob-exclude");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.routes.iter().all(|route| route.route != "/health"));
}

#[test]
fn merge_file_routes_skips_files_without_handlers() {
    let root = Path::new("/repo");
    let file = LangFileFacts {
        path: root.join("app.go"),
        ..Default::default()
    };
    let mut facts = HashMap::new();
    super::merge_file_routes(root, &file, &mut facts, None, None, None);
    assert!(facts.is_empty());
}

#[test]
fn flask_fastapi_fixture_lists_literal_routes() {
    let report = analyze_project(&lang_fixture("python-flask-fastapi"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| route.file.ends_with("flask_app.py")));
    assert!(report
        .routes
        .iter()
        .any(|route| route.file.ends_with("fastapi_app.py")));
    assert!(report
        .routes
        .iter()
        .all(|route| !route.file.ends_with("computed.py")));
}

#[test]
fn rust_http_fixture_lists_literal_routes() {
    let report = analyze_project(&lang_fixture("rust-http"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/users" && route.file.ends_with("routes.rs")));
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/health" && route.file.ends_with("handlers.rs")));
    assert!(report
        .routes
        .iter()
        .all(|route| !route.file.ends_with("computed.rs")));
}

#[test]
fn aspnet_fixture_lists_literal_routes() {
    let report = analyze_project(&codebase_fixture("dotnet-aspnet-routes"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/users" && route.file.ends_with("Program.cs")));
    assert!(report
        .routes
        .iter()
        .any(|route| route.route == "/orders" && route.file.ends_with("UsersController.cs")));
    assert!(report
        .routes
        .iter()
        .all(|route| !route.file.ends_with("Computed.cs")));
}

#[test]
fn spring_fixture_lists_literal_routes() {
    let report = analyze_project(&lang_fixture("java-spring"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| { route.route == "/api/users" && route.file.ends_with("Users.java") }));
    assert!(report
        .routes
        .iter()
        .all(|route| !route.file.ends_with("Computed.java")));
}

#[test]
fn kotlin_spring_fixture_lists_literal_routes() {
    let report = analyze_project(&lang_fixture("kotlin-spring"), None, &[]).unwrap();
    assert!(report
        .routes
        .iter()
        .any(|route| { route.route == "/api/users" && route.file.ends_with("Users.kt") }));
    assert!(report
        .routes
        .iter()
        .all(|route| !route.file.ends_with("Computed.kt")));
}

#[path = "lang_resource_tests.rs"]
mod resource_tests;

fn mount_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes")
        .join(name)
}

fn route_set(report: &crate::server_routes::ProjectReport) -> Vec<(&str, &str, &str)> {
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    rows
}

#[test]
fn fastapi_mount_prefixes_project_proven_mounts_and_warn_on_computed() {
    let report = analyze_project(&mount_fixture("fastapi"), None, &[]).unwrap();
    let rows = route_set(&report);
    assert!(
        rows.contains(&("api.py", "GET", "/v1/shop/bins")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("api.py", "GET", "/v1/dual/items")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("api.py", "GET", "/v2/dual/items")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("api.py", "GET", "/outer/sub/nested/leaf")),
        "{rows:?}"
    );
    assert!(rows.contains(&("api.py", "GET", "/computed")), "{rows:?}");
    assert!(rows.contains(&("api.py", "GET", "/alone")), "{rows:?}");
    assert!(rows.contains(&("other.py", "GET", "/bins")), "{rows:?}");
    assert!(!rows.contains(&("api.py", "GET", "/bins")), "{rows:?}");
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file == "api.py" && d.message.contains("include_router prefix")),
        "{:?}",
        report.diagnostics
    );
    assert!(
        report
            .edges
            .iter()
            .any(|e| e.from == "client.py" && e.to == "/v1/shop/bins"),
        "{:?}",
        report.edges
    );
    assert!(
        report
            .edges
            .iter()
            .any(|e| e.from == "api.py" && e.to == "/v1/shop/bins"),
        "{:?}",
        report.edges
    );
}

#[test]
fn echo_mount_prefixes_project_proven_mounts_and_warn_on_computed() {
    let report = analyze_project(&mount_fixture("echo"), None, &[]).unwrap();
    let rows = route_set(&report);
    assert!(
        rows.contains(&("routes.go", "GET", "/v1/shop/bins")),
        "{rows:?}"
    );
    assert!(rows.contains(&("routes.go", "GET", "/v1/dual")), "{rows:?}");
    assert!(rows.contains(&("routes.go", "GET", "/v2/dual")), "{rows:?}");
    assert!(
        rows.contains(&("routes.go", "GET", "/computed")),
        "{rows:?}"
    );
    assert!(rows.contains(&("routes.go", "GET", "/alone")), "{rows:?}");
    assert!(
        rows.contains(&("other/routes.go", "GET", "/other-bins")),
        "{rows:?}"
    );
    assert!(
        !rows.contains(&("routes.go", "GET", "/shop/bins")),
        "{rows:?}"
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file == "app.go" && d.message.contains("AttachComputed")),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn gin_mount_prefixes_project_proven_mounts_and_warn_on_computed() {
    let report = analyze_project(&mount_fixture("gin"), None, &[]).unwrap();
    let rows = route_set(&report);
    assert!(
        rows.contains(&("routes.go", "GET", "/v1/shop/bins")),
        "{rows:?}"
    );
    assert!(rows.contains(&("routes.go", "GET", "/v1/dual")), "{rows:?}");
    assert!(rows.contains(&("routes.go", "GET", "/v2/dual")), "{rows:?}");
    assert!(
        rows.contains(&("routes.go", "GET", "/computed")),
        "{rows:?}"
    );
    assert!(rows.contains(&("routes.go", "GET", "/alone")), "{rows:?}");
    assert!(
        rows.contains(&("other/routes.go", "GET", "/other-bins")),
        "{rows:?}"
    );
    assert!(
        !rows.contains(&("routes.go", "GET", "/shop/bins")),
        "{rows:?}"
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file == "app.go" && d.message.contains("AttachComputed")),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn rocket_mount_prefixes_project_proven_mounts_and_warn_on_computed() {
    let report = analyze_project(&mount_fixture("rocket"), None, &[]).unwrap();
    let rows = route_set(&report);
    assert!(
        rows.contains(&("src/handlers.rs", "GET", "/v1/bins")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("src/handlers.rs", "GET", "/v1/dual")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("src/handlers.rs", "GET", "/v2/dual")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("src/handlers.rs", "GET", "/computed")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("src/handlers.rs", "GET", "/alone")),
        "{rows:?}"
    );
    assert!(rows.contains(&("src/lib.rs", "GET", "/bins")), "{rows:?}");
    assert!(rows.contains(&("src/other.rs", "GET", "/bins")), "{rows:?}");
    assert!(
        !rows.contains(&("src/handlers.rs", "GET", "/bins")),
        "{rows:?}"
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file == "src/lib.rs" && d.message.contains("Rocket mount prefix")),
        "{:?}",
        report.diagnostics
    );
}
