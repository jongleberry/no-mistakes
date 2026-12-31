use super::{analyze_project, fixture_root};
use crate::server_routes::EdgeKind;

#[test]
fn server_edges_report_context_calls_without_project_origin() {
    let root = fixture_root().with_file_name("tanstack-start-no-origin");
    let report = analyze_project(&root, None, &[]).unwrap();
    let warnings: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.file == "e2e/context.spec.ts" && d.message.contains("Playwright request"))
        .map(|d| d.line)
        .collect();
    assert_eq!(warnings, [5, 6, 7], "{:?}", report.diagnostics);
    assert!(report
        .edges
        .iter()
        .any(|e| e.from == "e2e/context.spec.ts" && e.to == "/api/items/*"));
    assert!(!report
        .edges
        .iter()
        .any(|e| e.from == "e2e/unrelated.spec.ts"));
    assert!(report.edges.iter().any(|edge| {
        edge.kind == EdgeKind::ClientCall
            && edge.from == "e2e/namespace.spec.ts"
            && edge.to == "/api/items/*"
    }));
}

#[test]
fn server_edges_keep_readable_origins_when_another_config_fails() {
    let root = fixture_root().with_file_name("playwright-request-discovery");
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(report
        .edges
        .iter()
        .any(|edge| edge.from == "e2e/items.spec.ts" && edge.to == "/api/items"));
    assert!(
        report.diagnostics.iter().any(|warning| {
            warning.file == "e2e/items.spec.ts"
                && warning.line == 4
                && warning.message.contains("playwright.invalid.config.ts")
                && !warning.message.contains("playwright.config.ts")
                && warning.message.contains("baseURL")
        }),
        "{:?}",
        report.diagnostics
    );
}
