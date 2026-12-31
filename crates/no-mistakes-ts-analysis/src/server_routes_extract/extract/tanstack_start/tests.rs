// no-mistakes-disable-file test-correspondence: exercises TanStack Start extraction through extract_program and has_server_route_shape_from_program
use super::path::{normalize_tanstack_path, tanstack_method};
use crate::server_routes_extract::extract::{extract_program, has_server_route_shape_from_program};
use crate::server_routes_extract::model::{FileFacts, Framework};
use crate::ts_routes::matcher;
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
fn normalizes_tanstack_route_paths_and_matches_urls() {
    for (input, reported, matching) in [
        ("/", "/", "/"),
        ("/_layout", "/", "/"),
        ("/(auth)/api/login", "/api/login", "/api/login"),
        (
            "/posts_/$postId/export",
            "/posts/:postId/export",
            "/posts/:postId/export",
        ),
        (
            "/{-$locale}/api/items",
            "/:locale/api/items",
            "/:locale?/api/items",
        ),
        (
            "/posts/{-$category}",
            "/posts/:category",
            "/posts/:category?",
        ),
        (
            "/files/{$name}.json",
            "/files/<str:name>.json",
            "/files/<str:name>.json",
        ),
        ("/user-{$id}", "/user-<str:id>", "/user-<str:id>"),
        (
            "/files/{$}.txt",
            "/files/<path:splat>.txt",
            "/files/<path:splat>.txt",
        ),
        ("/[$]/literal", "/$/literal", "/$/literal"),
        ("/[$]id", "/$id", "/$id"),
        ("/[_]layout/items", "/_layout/items", "/_layout/items"),
        ("/posts[_]/export", "/posts_/export", "/posts_/export"),
        (
            "/[(]auth[)]/api/login",
            "/(auth)/api/login",
            "/(auth)/api/login",
        ),
        ("/[.]well-known/$", "/.well-known/**", "/.well-known/**"),
        ("/api/auth/$", "/api/auth/**", "/api/auth/**"),
    ] {
        let got = normalize_tanstack_path(input);
        assert_eq!(got.reported, reported, "reported for {input}");
        assert_eq!(got.matching, matching, "matching for {input}");
    }

    assert!(matcher::matches("/api/items", "/:locale?/api/items"));
    assert!(matcher::matches("/en/api/items", "/:locale?/api/items"));
    assert!(!matcher::matches("/en/fr/api/items", "/:locale?/api/items"));
    assert!(matcher::matches(
        "/files/report.json",
        "/files/<str:name>.json"
    ));
    assert!(!matcher::matches(
        "/files/report.txt",
        "/files/<str:name>.json"
    ));
    assert!(matcher::matches("/user-42", "/user-<str:id>"));
    assert!(!matcher::matches("/other-42", "/user-<str:id>"));
    assert!(matcher::matches(
        "/files/a/b.txt",
        "/files/<path:splat>.txt"
    ));
    assert_eq!(tanstack_method("HEAD"), Some("head"));
    assert_eq!(tanstack_method("CUSTOM"), None);
}

#[test]
fn follows_same_file_consts_and_warns_on_unanalyzable_forms() {
    let (facts, has_shape) = parse_extract("src/routes/api/url-and-handler-forms.ts");
    assert!(has_shape);
    let pairs: Vec<_> = facts
        .routes
        .iter()
        .map(|r| (r.method.as_str(), r.raw_path.as_str(), r.path.as_str()))
        .collect();
    for expected in [
        ("post", "/api/login", "/api/login"),
        ("get", "/posts/:postId/export", "/posts/:postId/export"),
        ("get", "/:locale/api/items", "/:locale?/api/items"),
        ("get", "/files/<str:name>.json", "/files/<str:name>.json"),
        ("get", "/user-<str:id>", "/user-<str:id>"),
        ("get", "/$/literal", "/$/literal"),
        ("get", "/api/const-opts", "/api/const-opts"),
        ("delete", "/api/const-opts", "/api/const-opts"),
        ("post", "/api/override-server", "/api/override-server"),
        ("put", "/api/override-handlers", "/api/override-handlers"),
        ("get", "/api/override-method", "/api/override-method"),
    ] {
        assert!(
            pairs.contains(&expected),
            "missing {expected:?} in {pairs:?}"
        );
    }
    assert!(
        !pairs.iter().any(|(_, p, _)| *p == "/api/cleared-server"),
        "cleared server should emit no route: {pairs:?}"
    );
    assert!(
        !pairs
            .iter()
            .any(|(m, p, _)| *p == "/api/override-handlers" && *m == "get"),
        "overridden handlers should drop early GET: {pairs:?}"
    );
    assert_eq!(
        facts
            .routes
            .iter()
            .filter(|r| r.raw_path == "/api/override-method" && r.method == "get")
            .map(|r| r.line)
            .collect::<Vec<_>>(),
        vec![69]
    );
    let messages: Vec<_> = facts.diagnostics.iter().map(|(_, m)| m.as_str()).collect();
    assert_eq!(messages.len(), 9, "unexpected diagnostics: {messages:?}");
    assert_eq!(
        messages
            .iter()
            .filter(|m| m.contains("route options.") && !m.contains("server route options."))
            .count(),
        3
    );
    assert_eq!(
        messages
            .iter()
            .filter(|m| m.contains("server route options."))
            .count(),
        2
    );
    assert_eq!(
        messages
            .iter()
            .filter(|m| m.contains("handlers spread."))
            .count(),
        2
    );
    assert!(messages.iter().any(|m| m.contains("handler key.")));
    assert_eq!(
        messages
            .iter()
            .filter(|m| m.contains("handler spread."))
            .count(),
        1
    );
}
