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
        ("src/handlers.rs", "GET", "/computed"),
        ("src/handlers.rs", "GET", "/alone"),
        ("src/lib.rs", "GET", "/bins"),
        ("src/other.rs", "GET", "/bins"),
    ] {
        assert!(rows.contains(&expected), "{rows:?}");
    }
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
