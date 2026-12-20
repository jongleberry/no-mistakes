use super::{run, server_fixture, stdout};

#[test]
fn bun_serve_reports_only_selected_dynamic_route_keys() {
    let root = server_fixture("bun");
    let output = run(&[
        "server",
        "--root",
        root.to_str().unwrap(),
        "--json",
        "routes",
        "src/dynamic.ts",
    ]);
    assert!(output.status.success());
    assert_eq!(stdout(&output).trim(), "[]");
    let warnings = String::from_utf8_lossy(&output.stderr);
    assert!(
        warnings.contains("src/dynamic.ts:4: Unanalyzable Bun.serve"),
        "{warnings}"
    );
    assert!(!warnings.contains("src/server.ts:"), "{warnings}");
}
