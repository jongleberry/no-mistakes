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
                && warning.message.contains("static path")
                && !warning.message.contains("playwright.config.ts")
                && warning.message.contains("baseURL")
        }),
        "{:?}",
        report.diagnostics
    );
}

#[test]
fn server_edges_distinguish_dynamic_paths_from_failed_origins() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/playwright-request-mixed",
    )
    .canonicalize()
    .unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();
    assert!(!report
        .edges
        .iter()
        .any(|edge| edge.kind == EdgeKind::ClientCall));
    let mut warnings: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| d.file.ends_with(".spec.ts"))
        .map(|d| (d.file.as_str(), d.line, d.message.as_str()))
        .collect();
    warnings.sort_unstable();
    let dynamic = "Cannot resolve Playwright request. Use a static method, URL and baseURL.";
    assert_eq!(warnings, [
        ("broken/dynamic.spec.ts", 4, dynamic),
        ("broken/relative.spec.ts", 4, "Cannot read Playwright baseURL from playwright.broken.config.ts. Check the config and its projects."),
        ("readable/dynamic.spec.ts", 4, dynamic),
        ("readable/dynamic.spec.ts", 8, "Cannot resolve Playwright request. Check the static path and which project owns this file. The baseURL may be unreadable in playwright.broken.config.ts."),
    ]);
}

#[test]
fn server_edges_warn_on_project_overrides_and_keep_readable_sibling_links() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/playwright-request-overrides",
    )
    .canonicalize()
    .unwrap();
    let report = analyze_project(&root, None, &[]).unwrap();
    let clients: Vec<_> = report
        .edges
        .iter()
        .filter(|edge| edge.kind == EdgeKind::ClientCall)
        .map(|edge| (edge.from.as_str(), edge.to.as_str()))
        .collect();
    assert_eq!(clients, [("sibling/items.spec.ts", "/api/items")]);
    let mut warned: Vec<_> = report
        .diagnostics
        .iter()
        .filter(|d| {
            d.message.contains("playwright.broken.config.ts") && d.message.contains("baseURL")
        })
        .map(|d| (d.file.as_str(), d.line))
        .collect();
    warned.sort_unstable();
    assert_eq!(
        warned,
        [
            ("e2e/ignored.spec.ts", 4),
            ("e2e/items.test.ts", 4),
            ("other/items.spec.ts", 4),
            ("sibling/items.spec.ts", 4),
        ],
        "{:?}",
        report.diagnostics
    );
}
