// no-mistakes-disable-file test-correspondence: exercises go_http::link end-to-end through server_routes::analyze_project
use crate::server_routes::analyze_project;
use std::path::PathBuf;

fn mount_fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes")
        .join(name)
}

fn assert_go_mount_fixture(name: &str) {
    let root = mount_fixture(name);
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    for expected in [
        ("routes.go", "GET", "/v1/shop/bins"),
        ("routes.go", "GET", "/v1/dual"),
        ("routes.go", "GET", "/v2/dual"),
        ("routes.go", "GET", "/computed"),
        ("routes.go", "GET", "/alone"),
        ("other/routes.go", "GET", "/other-bins"),
    ] {
        assert!(rows.contains(&expected), "{rows:?}");
    }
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
fn echo_mount_prefixes_project_proven_mounts_and_warn_on_computed() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/echo");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert_go_mount_fixture("echo");
    let rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    assert!(
        rows.contains(&("nested.go", "GET", "/v1/nested/leaf")),
        "{rows:?}"
    );
    assert!(
        rows.contains(&("sub/routes.go", "GET", "/v1/sub-bins")),
        "{rows:?}"
    );
}

#[test]
fn gin_mount_prefixes_project_proven_mounts_and_warn_on_computed() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/gin");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert_go_mount_fixture("gin");
    assert!(
        report
            .routes
            .iter()
            .all(|r| r.route != "/test-only/shop/bins"),
        "{:?}",
        report.routes
    );
}

#[test]
fn go_interface_group_call_warns_without_warning_on_stdlib_calls() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/go-interface");
    let report = analyze_project(&root, None, &[]).unwrap();
    for needle in ["reg.Attach", "attachFn"] {
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.file == "routes.go" && d.message.contains(needle)),
            "missing diagnostic {needle:?}: {:?}",
            report.diagnostics
        );
    }
    assert!(
        !report
            .diagnostics
            .iter()
            .any(|d| d.message.contains("ListenAndServe")),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn go_shadowed_group_variable_stays_in_its_block_scope() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/go-shadow");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    assert_eq!(
        rows,
        vec![
            ("routes.go", "GET", "/v1/outer"),
            ("routes.go", "GET", "/v2/inner"),
        ]
    );
}

#[test]
fn go_scope_matrix_propagates_assign_and_scopes_declarations() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/go-scope-matrix");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    for expected in [
        ("GET", "/if-new/eq"),
        ("GET", "/if-inner/inner"),
        ("GET", "/if-outer/outer"),
        ("GET", "/for-new/eq"),
        ("GET", "/for-inner/inner"),
        ("GET", "/for-outer/outer"),
        ("GET", "/sw-new/eq"),
        ("GET", "/sw-inner/inner"),
        ("GET", "/sw-outer/outer"),
        ("GET", "/blk-new/eq"),
        ("GET", "/blk-inner/inner"),
        ("GET", "/blk-outer/outer"),
        ("GET", "/var-assigned/items"),
        ("GET", "/var-inner/inner"),
        ("GET", "/var-outer/outer"),
    ] {
        assert!(rows.contains(&expected), "missing {expected:?} in {rows:?}");
    }
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
}

#[test]
fn go_mixed_and_local_cross_file_helpers_keep_all_expected_mounts() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/gin-mixed");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    for expected in [
        ("routes.go", "GET", "/local/shared"),
        ("routes.go", "GET", "/cross/shared"),
        ("routes.go", "GET", "/v1/mixed"),
        ("routes.go", "GET", "/mixed"),
    ] {
        assert!(rows.contains(&expected), "missing {expected:?} in {rows:?}");
    }
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file == "app.go" && d.message.contains("AttachMixed")),
        "{:?}",
        report.diagnostics
    );
}

#[path = "link_tests/parameters.rs"]
mod parameters;

#[test]
fn route_target_ownership_uses_go_package_clause_for_versioned_paths() {
    let report = analyze_project(&mount_fixture("go-version"), None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let rows: Vec<_> = report
        .routes
        .iter()
        .map(|route| (route.file.as_str(), route.route.as_str()))
        .collect();
    assert_eq!(rows, [("api/v2/routes.go", "/v1/items")]);
}
