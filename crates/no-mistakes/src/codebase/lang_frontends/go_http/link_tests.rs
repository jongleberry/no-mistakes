// no-mistakes-disable-file test-correspondence: exercises go_http::link end-to-end through server_routes::analyze_project
use crate::server_routes::analyze_project;
use std::path::PathBuf;

fn assert_go_mount_fixture(name: &str) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes")
        .join(name);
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

#[test]
fn go_local_chain_preserves_each_mount_and_stops_at_cycles_and_depth_limit() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/gin-chain");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/a/first",
            "/b/second",
            "/end",
            "/leaf",
            "/one/outer/local",
            "/one/outer/shop/bins",
            "/tree/leaf",
            "/two/outer/local",
            "/two/outer/shop/bins"
        ]
    );
    assert_eq!(report.diagnostics.len(), 2, "{:?}", report.diagnostics);
    for name in ["recursive", "Register"] {
        assert!(report.diagnostics.iter().any(|d| d.message.contains(name)));
    }
}

#[test]
fn gin_parameter_mounts_follow_the_receiver_across_files_and_calls() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/gin-params");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/admin/audit",
            "/admin/derived/a",
            "/first/x",
            "/inside/a",
            "/inside/right/x",
            "/known/ok",
            "/one/forwarded",
            "/one/last",
            "/outside/derived/b",
            "/outside/left/y",
            "/public/bins",
            "/public/derived/b",
            "/public/shop/stock",
            "/raw",
            "/second/y",
            "/unknown",
            "/v1/version",
            "/zero/initial"
        ]
    );
    assert_eq!(report.diagnostics.len(), 2, "{:?}", report.diagnostics);
    for needle in ["Mixed", "parameter"] {
        assert!(report
            .diagnostics
            .iter()
            .any(|d| d.message.contains(needle)));
    }
}

#[test]
fn echo_parameter_mounts_follow_group_bindings_and_local_variadics() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/echo-params");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/audit",
            "/one/forwarded",
            "/open/store/bins",
            "/private/audit",
            "/store/bins",
            "/two/local"
        ]
    );
    assert_eq!(report.diagnostics.len(), 2, "{:?}", report.diagnostics);
    assert!(report
        .diagnostics
        .iter()
        .all(|d| d.message.contains("Pair")));
}
