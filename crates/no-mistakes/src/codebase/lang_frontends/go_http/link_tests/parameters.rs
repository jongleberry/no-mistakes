use super::{analyze_project, PathBuf};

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
