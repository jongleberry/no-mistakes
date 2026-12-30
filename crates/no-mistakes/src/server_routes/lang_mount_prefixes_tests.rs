use crate::server_routes::analyze_project;
use std::path::PathBuf;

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
