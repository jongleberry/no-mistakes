// no-mistakes-disable-file test-correspondence: exercises rust_http::link end-to-end through server_routes::analyze_project
use crate::server_routes::analyze_project;
use std::path::PathBuf;

#[test]
fn rocket_mount_prefixes_project_proven_mounts_and_warn_on_computed() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/rocket");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    for expected in [
        ("src/handlers.rs", "GET", "/v1/bins"),
        ("src/handlers.rs", "GET", "/v1/dual"),
        ("src/handlers.rs", "GET", "/v2/dual"),
        ("src/handlers.rs", "GET", "/v3/bins"),
        ("src/handlers.rs", "GET", "/computed"),
        ("src/handlers.rs", "GET", "/alone"),
        ("src/handlers.rs", "GET", "/v1/mixed"),
        ("src/handlers.rs", "GET", "/mixed"),
        ("src/lib.rs", "GET", "/bins"),
        ("src/other.rs", "GET", "/bins"),
    ] {
        assert!(rows.contains(&expected), "{rows:?}");
    }
    assert!(
        !rows.contains(&("src/handlers.rs", "GET", "/bins")),
        "{rows:?}"
    );
    for needle in ["Rocket mount prefix", "Rocket mount routes![] target"] {
        assert!(
            report
                .diagnostics
                .iter()
                .any(|d| d.file == "src/lib.rs" && d.message.contains(needle)),
            "missing diagnostic {needle:?}: {:?}",
            report.diagnostics
        );
    }
}

#[test]
fn rocket_inline_module_mounts_preserve_prefix() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/rocket-inline");
    let report = analyze_project(&root, None, &[]).unwrap();
    let routes: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.file.as_str(), r.method.as_str(), r.route.as_str()))
        .collect();
    assert_eq!(
        routes,
        vec![
            ("src/lib.rs", "GET", "/users"),
            ("src/lib.rs", "GET", "/users/detail"),
        ]
    );
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
}

#[test]
fn rocket_reexport_follows_pub_use_and_warns_on_missing_handler() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/rocket-reexport");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(
        report
            .routes
            .iter()
            .any(|r| r.file == "src/inner.rs" && r.route == "/v1/bins"),
        "{:?}",
        report.routes
    );
    assert!(
        report
            .diagnostics
            .iter()
            .any(|d| d.file == "src/lib.rs" && d.message.contains("handlers::missing")),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn rocket_shadowed_inline_modules_resolve_to_their_own_scope() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/rocket-shadow");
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
            ("src/lib.rs", "GET", "/"),
            ("src/lib.rs", "GET", "/v1/users"),
            ("src/lib.rs", "GET", "/v2/users"),
        ]
    );
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
}

#[test]
fn rust_scope_matrix_preserves_rocket_actix_and_axum_prefixes() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/rust-scope-matrix");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.route.as_str()))
        .collect();
    rows.sort_unstable();
    for expected in [
        ("GET", "/bare/bare"),
        ("GET", "/crate-bare/bare"),
        ("GET", "/self-bare/bare"),
        ("GET", "/sup/bare"),
        ("GET", "/mod/mod-path"),
        ("GET", "/crate-mod/mod-path"),
        ("GET", "/self-mod/mod-path"),
        ("GET", "/use/via-use"),
        ("GET", "/alias/via-alias"),
        ("GET", "/deep-root/deep"),
        ("GET", "/outer-rel/deep"),
        ("GET", "/outer-self/deep"),
        ("GET", "/alpha/same"),
        ("GET", "/beta/same"),
        ("GET", "/actix-local/items"),
        ("GET", "/parent/root"),
        ("GET", "/glob/users"),
        ("GET", "/grouped/list"),
        ("GET", "/actix-use/ext"),
        ("GET", "/actix-qual/items"),
        ("GET", "/api/top"),
        ("GET", "/api/nested/sub"),
        ("GET", "/api-use/top"),
        ("GET", "/api-use/nested/sub"),
    ] {
        assert!(rows.contains(&expected), "missing {expected:?} in {rows:?}");
    }
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
}

#[test]
fn rust_globs_respect_explicit_names_block_aliases_and_crate_roots() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/rust-globs");
    let report = analyze_project(&root, None, &[]).unwrap();
    let mut paths: Vec<_> = report.routes.iter().map(|r| r.route.as_str()).collect();
    paths.sort_unstable();
    assert_eq!(
        paths,
        [
            "/a/first",
            "/api/v1/shared",
            "/b/second",
            "/c/first",
            "/crate/root",
            "/explicit/second",
            "/export/shared",
            "/inline/nested",
            "/other"
        ]
    );
    assert_eq!(report.diagnostics.len(), 2, "{:?}", report.diagnostics);
    assert!(report
        .diagnostics
        .iter()
        .all(|d| d.message.contains("glob imports")));
}

#[test]
fn route_target_ownership_keeps_binary_imports_and_library_paths() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/mount-prefixes/rust-targets");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report.diagnostics.is_empty(), "{:?}", report.diagnostics);
    let mut rows: Vec<_> = report
        .routes
        .iter()
        .map(|route| (route.file.as_str(), route.route.as_str()))
        .collect();
    rows.sort_unstable();
    assert_eq!(
        rows,
        [
            ("app/benches/speed.rs", "/speed/speed"),
            ("app/examples/demo.rs", "/demo/demo"),
            ("app/src/bin/admin.rs", "/admin/admin"),
            ("app/src/handlers.rs", "/api/index"),
            ("app/src/handlers.rs", "/api/list"),
            ("app/src/lib.rs", "/lib/shared"),
            ("peer/src/main.rs", "/main/main"),
        ]
    );
}
