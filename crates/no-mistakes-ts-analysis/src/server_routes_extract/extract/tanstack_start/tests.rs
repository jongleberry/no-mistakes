// no-mistakes-disable-file test-correspondence: exercises TanStack Start extraction through extract_program and has_server_route_shape_from_program
use super::path::{normalize_tanstack_path, tanstack_method};
use crate::server_routes_extract::extract::{extract_program, has_server_route_shape_from_program};
use crate::server_routes_extract::model::{FileFacts, Framework};
use std::path::{Path, PathBuf};

fn fixture_file(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/server-routes/tanstack-start")
        .join(rel)
}

fn parse_extract(rel: &str) -> (FileFacts, bool) {
    let path = fixture_file(rel);
    let source = std::fs::read_to_string(&path).unwrap();
    no_mistakes_ts_facts::ast::with_program(&path, &source, |program, _| {
        (
            extract_program(&path, &source, program),
            has_server_route_shape_from_program(&path, &source, program),
        )
    })
    .unwrap()
}

#[test]
fn server_route_shape_distinguishes_handlers_from_ui_routes() {
    let (health, health_shape) = parse_extract("src/routes/api/health.ts");
    assert!(health_shape);
    assert_eq!(health.routes.len(), 3);
    assert!(health
        .routes
        .iter()
        .all(|r| r.framework == Framework::TanstackStart && r.raw_path == "/api/health"));

    let (about, about_shape) = parse_extract("src/routes/about.tsx");
    assert!(!about_shape);
    assert!(about.routes.is_empty());
    assert!(about.diagnostics.is_empty());
}

#[test]
fn extracts_namespace_const_block_fn_chained_and_dynamic_variants() {
    let (facts, has_shape) = parse_extract("src/routes/api/variants.ts");
    assert!(has_shape);
    let pairs: Vec<_> = facts
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.raw_path.as_str()))
        .collect();
    assert!(pairs.contains(&("get", "/api/const-path")), "{pairs:?}");
    assert!(pairs.contains(&("post", "/api/fn-expr")), "{pairs:?}");
    assert!(pairs.contains(&("patch", "/api/chained")), "{pairs:?}");
    assert!(
        facts
            .diagnostics
            .iter()
            .any(|(_, msg)| msg.contains("Unanalyzable TanStack Start server route path")),
        "{:?}",
        facts.diagnostics
    );
}

#[test]
fn ignores_shadowed_factory_and_reports_dynamic_handlers() {
    let (facts, has_shape) = parse_extract("src/routes/api/edge-cases.ts");
    assert!(!has_shape);
    assert!(facts.routes.is_empty());
    assert!(
        facts
            .diagnostics
            .iter()
            .any(|(_, msg)| msg.contains("Unanalyzable TanStack Start server route handlers")),
        "{:?}",
        facts.diagnostics
    );
}

#[test]
fn normalizes_tanstack_route_paths() {
    assert_eq!(normalize_tanstack_path("/"), "/");
    assert_eq!(normalize_tanstack_path("/_layout"), "/");
    assert_eq!(
        normalize_tanstack_path("/_authed/api/items/$id"),
        "/api/items/:id"
    );
    assert_eq!(
        normalize_tanstack_path("/[.]well-known/$"),
        "/.well-known/**"
    );
    assert_eq!(normalize_tanstack_path("/api/auth/$"), "/api/auth/**");
    assert_eq!(tanstack_method("HEAD"), Some("head"));
    assert_eq!(tanstack_method("CUSTOM"), None);
}

#[test]
fn skips_non_handler_options_and_shadows_with_local_bindings() {
    let (facts, has_shape) = parse_extract("src/routes/api/shadow-variants.ts");
    assert!(!has_shape);
    assert!(facts.routes.is_empty());
    assert!(
        facts
            .diagnostics
            .iter()
            .any(|(_, msg)| msg.contains("Unanalyzable TanStack Start server route handlers")),
        "{:?}",
        facts.diagnostics
    );
}
