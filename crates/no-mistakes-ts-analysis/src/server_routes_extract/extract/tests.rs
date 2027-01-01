use super::extract_program;
use std::path::Path;

#[test]
fn mounted_routes_keep_handler_query_keys() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/routes/mounted/fixture/backend/routes.ts");
    let source = std::fs::read_to_string(&file).unwrap();
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &source, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = extract_program(&file, &source, &parsed.program);
    assert_eq!(facts.routes.len(), 2);
    let song = &facts.routes[0];
    assert_eq!(song.query_params, ["tone"]);
    assert_eq!(
        facts.bindings[&song.binding].prefixes,
        ["/api/v2/birds", "/api/v2/wings"]
    );
    assert_eq!(facts.routes[1].raw_path, "/feed/seed");
    assert_eq!(facts.diagnostics.len(), 1);
}

#[test]
fn mounted_dynamic_options_report_the_affected_sites() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/routes/mounted/fixture/backend/uncertain.ts");
    let source = std::fs::read_to_string(&file).unwrap();
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &source, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = extract_program(&file, &source, &parsed.program);
    assert!(facts.routes.is_empty());
    assert_eq!(facts.diagnostics.len(), 7);
}

#[test]
fn mounted_plugins_restore_receiver_and_versions_require_uri_mode() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/routes/mounted/variants.ts");
    let source = std::fs::read_to_string(&file).unwrap();
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &source, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = extract_program(&file, &source, &parsed.program);
    let song = &facts.routes[0];
    assert_eq!(facts.bindings[&song.binding].prefixes, ["/park/owl"]);
    assert_eq!(facts.routes[1].raw_path, "/nest/egg");
    assert_eq!(facts.routes[2].raw_path, "/nest/twig");
    assert_eq!(facts.routes[3].raw_path, "/sky");
    assert_eq!(facts.diagnostics.len(), 2);
}

#[test]
fn mounted_shared_module_keeps_each_apps_settings() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/routes/mounted/shared.ts");
    let source = std::fs::read_to_string(&file).unwrap();
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &source, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = extract_program(&file, &source, &parsed.program);
    let paths: Vec<_> = facts
        .routes
        .iter()
        .map(|route| {
            (
                &facts.bindings[&route.binding].prefixes,
                route.raw_path.as_str(),
            )
        })
        .collect();
    assert_eq!(paths.len(), 4, "{paths:?}");
    assert_eq!(*paths[0].0, ["/amber/v3/reeds"]);
    assert_eq!(*paths[1].0, ["/jade/reeds"]);
    assert_eq!(paths[2].1, "/east/bud");
    assert_eq!(paths[3].1, "/west/bud");
    assert_eq!(
        facts.diagnostics,
        [(8, "Cannot resolve NestJS global prefix".into())]
    );
}

#[test]
fn get_lookups_leave_only_the_registration() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/server-ast-routes/lookup/fixture/shop.ts");
    let source = std::fs::read_to_string(&file).unwrap();
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &source, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = extract_program(&file, &source, &parsed.program);
    assert_eq!(facts.routes.len(), 1);
    assert_eq!(facts.routes[0].raw_path, "/loom");
}

#[test]
fn get_lookups_preserve_saved_route_handlers() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/server-ast-routes/mixed/fixture/backend/api/routes.ts");
    let source = std::fs::read_to_string(&file).unwrap();
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &source, oxc_span::SourceType::ts()).parse();
    let facts = extract_program(&file, &source, &parsed.program);
    let books: Vec<_> = facts
        .routes
        .iter()
        .filter(|route| route.raw_path == "/books/:id")
        .map(|route| (route.binding.as_str(), route.method.as_str()))
        .collect();
    assert_eq!(books, [("expressApp", "get")]);
}

#[test]
fn deleting_a_cookie_does_not_register_a_route() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/server-ast-routes/cookie-delete/fixture/app/api/clear/route.ts");
    let source = std::fs::read_to_string(&file).unwrap();
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &source, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = extract_program(&file, &source, &parsed.program);
    assert!(facts.routes.is_empty());
}

#[test]
fn express_middleware_keeps_each_registration_on_its_app() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/server-route-client-boundary/fixture/express-chain/api/users/routes.ts");
    let source = std::fs::read_to_string(&file).unwrap();
    let arena = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&arena, &source, oxc_span::SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = extract_program(&file, &source, &parsed.program);
    let mut routes: Vec<_> = facts
        .routes
        .iter()
        .map(|r| (r.binding.as_str(), r.method.as_str(), r.raw_path.as_str()))
        .collect();
    routes.sort_unstable();
    assert_eq!(
        routes,
        [
            ("app", "get", "/count"),
            ("app", "get", "/users"),
            ("app", "post", "/users"),
        ]
    );
}
