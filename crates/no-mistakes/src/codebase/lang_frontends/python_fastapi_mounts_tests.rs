// no-mistakes-disable-file test-correspondence: exercises python_fastapi_mounts end-to-end through server_routes::analyze_project
use crate::server_routes::analyze_project;
use std::path::PathBuf;

#[test]
fn fastapi_mount_prefixes_project_proven_mounts_and_warn_on_computed() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/fastapi");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    for expected in [
        ("api.py", "GET", "/v1/shop/bins"),
        ("api.py", "GET", "/v1/dual/items"),
        ("api.py", "GET", "/v2/dual/items"),
        ("api.py", "GET", "/root/outer/sub/nested/leaf"),
        ("api.py", "GET", "/computed"),
        ("api.py", "GET", "/alone"),
        ("api.py", "GET", "/own"),
        ("api.py", "GET", "/pass"),
        ("api.py", "GET", "/loop"),
        ("api.py", "GET", "/v1/mixed/both"),
        ("api.py", "GET", "/both"),
        ("other.py", "GET", "/bins"),
    ] {
        assert!(rows.contains(&expected), "{rows:?}");
    }
    assert!(!rows.contains(&("api.py", "GET", "/bins")), "{rows:?}");
    for needle in [
        "include_router prefix",
        "include_router target",
        "include_router receiver or target",
        "router prefix",
        "passed to a call that cannot be followed",
        "Cyclic FastAPI include_router mount",
    ] {
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.file == "api.py" && d.message.contains(needle)),
            "missing diagnostic {needle:?}: {:?}",
            report.diagnostics
        );
    }
    for from in ["client.py", "api.py"] {
        assert!(
            report
                .edges
                .iter()
                .any(|e| e.from == from && e.to == "/v1/shop/bins"),
            "{:?}",
            report.edges
        );
    }
}

#[test]
fn fastapi_factory_and_helper_preserve_known_prefixes_and_warn_on_unknown_receiver() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/fastapi-factory");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    assert!(
        rows.contains(&("users.py", "GET", "/api/users")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("helper.py", "GET", "/v2/items/bins")),
        "{rows:?}"
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file == "helper.py" && d.message.contains("include_router receiver")),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn fastapi_shadowing_keeps_factory_and_nested_scopes_separate() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/fastapi-shadow");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    assert!(
        rows.contains(&("routes.py", "GET", "/api/plain/ping")),
        "{rows:?}"
    );
    assert!(rows.contains(&("routes.py", "GET", "/{item_id}")), "{rows:?}");
    assert!(
        !rows.iter().any(|(_, _, path)| path == &"/api/plain/*"),
        "{rows:?}"
    );
    assert!(
        !report
            .routes
            .iter()
            .any(|r| r.raw_path == "/api/plain/{item_id}"),
        "{:?}",
        report.routes
    );
    assert!(
        !rows.iter().any(|(_, _, path)| path == &"/p/plain/ping"),
        "{rows:?}"
    );
    for needle in ["router prefix", "include_router receiver"] {
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.file == "routes.py" && d.message.contains(needle)),
            "missing diagnostic {needle:?}: {:?}",
            report.diagnostics
        );
    }
}

#[test]
fn fastapi_route_gap_kind_is_distinct_from_django() {
    use crate::codebase::ts_source::SourceStore;
    assert_eq!(
        SourceStore::python_route_gap_kind("Cannot resolve FastAPI include_router prefix."),
        "fastapi-route-unresolved"
    );
    assert_eq!(
        SourceStore::python_route_gap_kind("Cannot resolve Django include() prefix."),
        "django-route-unresolved"
    );
}

#[test]
fn fastapi_options_warn_only_for_possible_prefixes_in_router_files() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/fastapi-options");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r|r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["/known/two","/one","/two"]);
    assert_eq!(report.diagnostics.len(),2,"{:?}",report.diagnostics);
    assert!(report.diagnostics.iter().all(|d| d.file=="api.py" && d.message.contains("prefix")));
}
