use super::*;
use crate::fetch::visitor::FetchVisitor;
use crate::ts_http_calls::extract_http_calls;
use crate::ts_routes::refs::extract_route_refs;
use oxc_allocator::Allocator;
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::path::Path;

const EXPECTED_CASES: &[(&str, Option<&str>)] = &[
    ("/api/absent", Some("GET")),
    ("/api/empty-obj", Some("GET")),
    ("/api/headers-only", Some("GET")),
    ("/api/undef-init", Some("GET")),
    ("/api/null-init", Some("GET")),
    ("/api/void-init", Some("GET")),
    ("/api/method-undef", Some("GET")),
    ("/api/lit-post", Some("POST")),
    ("/api/lit-lower", Some("PATCH")),
    ("/api/lit-template", Some("DELETE")),
    ("/api/lit-ts-wrap", Some("PUT")),
    ("/api/const-verb", Some("DELETE")),
    ("/api/const-chained", Some("DELETE")),
    ("/api/const-key", Some("POST")),
    ("/api/const-opts", Some("PATCH")),
    ("/api/spread-safe-const", Some("GET")),
    ("/api/spread-before", Some("DELETE")),
    ("/api/spread-after", None),
    ("/api/spread-only", None),
    ("/api/spread-arg", None),
    ("/api/spread-and-headers", Some("POST")),
    ("/api/spread-and-cache", Some("GET")),
    ("/api/spread-and-method", None),
    ("/api/spread-and-unknown", None),
    ("/api/param-opts", None),
    ("/api/param-method", None),
    ("/api/cond-disagree", None),
    ("/api/cond-agree", Some("POST")),
    ("/api/cond-opts-disagree", None),
    ("/api/cond-opts-agree", Some("POST")),
    ("/api/req-default", Some("GET")),
    ("/api/req-post", Some("POST")),
    ("/api/req-unreadable", None),
    ("/api/req-keep", Some("POST")),
    ("/api/req-override", Some("PUT")),
    ("/api/req-override-unknown", None),
    ("/api/req-const", Some("DELETE")),
    ("/api/call-opts", None),
    ("/api/call-method", None),
    ("/api/member-method", None),
    ("/api/dynamic-key", None),
    ("/api/getter-method", None),
    ("/api/empty-method", None),
    ("/api/let-verb", None),
    ("/api/var-verb", None),
    ("/api/exported-opts", None),
    ("/api/mutated-opts", None),
    ("/api/mutated-by-member-opts", None),
    ("/api/shadow-undef", None),
    ("/api/ns-shadow", Some("POST")),
    ("/api/ns-outer", Some("DELETE")),
];

fn fixture_source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/ast-snippets/fetch-method/fixture")
        .join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read fixture {}: {e}", path.display()))
}

#[test]
fn empty_env_extracts_default_get() {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, "fetch('/api/items')", SourceType::ts()).parse();
    let env = FetchMethodEnv::empty();
    let oxc_ast::ast::Statement::ExpressionStatement(stmt) = &parsed.program.body[0] else {
        panic!("expected expression statement");
    };
    let oxc_ast::ast::Expression::CallExpression(call) = &stmt.expression else {
        panic!("expected call expression");
    };
    assert_eq!(
        extract_fetch_method(&call.arguments, &env).as_deref(),
        Some("GET")
    );
}

#[test]
fn ts_http_calls_matches_full_fetch_method_matrix() {
    let source = fixture_source("cases.ts");
    let calls = extract_http_calls(&source, &["/api/"]);
    let actual: Vec<(&str, Option<&str>)> = calls
        .iter()
        .map(|call| (call.path.as_str(), call.method.as_deref()))
        .collect();
    assert_eq!(actual, EXPECTED_CASES);
}

#[test]
fn ts_routes_matches_full_fetch_method_matrix() {
    let source = fixture_source("cases.ts");
    let refs = extract_route_refs(&source, "cases.ts");
    let actual: Vec<(&str, Option<&str>)> = refs
        .iter()
        .filter(|r| r.pattern != "/api/url-obj")
        .map(|r| (r.pattern.as_str(), r.method.as_deref()))
        .collect();
    assert_eq!(actual, EXPECTED_CASES);
    let url_obj = refs
        .iter()
        .find(|r| r.pattern == "/api/url-obj")
        .expect("url-obj route ref");
    assert_eq!(url_obj.method.as_deref(), Some("GET"));
}

#[test]
fn fetch_visitor_matches_full_fetch_method_matrix() {
    let source = fixture_source("cases.ts");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    let mut visitor = FetchVisitor::new(&source, "cases.ts", false, false);
    visitor.visit_program(&parsed.program);

    // Exclude non-`/api/` dynamic Request calls (escaped and shadowed) when comparing
    // the static-path matrix cases.
    let actual: Vec<(&str, &str)> = visitor
        .fetches
        .iter()
        .filter(|f| f.path.starts_with("/api/"))
        .map(|f| (f.path.as_str(), f.method.as_str()))
        .collect();
    let expected: Vec<(&str, &str)> = EXPECTED_CASES
        .iter()
        .map(|&(path, method)| (path, method.unwrap_or("unknown")))
        .collect();
    assert_eq!(actual, expected);

    // Escaped Request must report unknown method, unless explicitly overridden.
    let escaped_methods: Vec<(&str, &str)> = visitor
        .fetches
        .iter()
        .filter(|f| f.raw_path == "escapedReq")
        .map(|f| (f.path.as_str(), f.method.as_str()))
        .collect();
    assert_eq!(
        escaped_methods,
        vec![("dynamic", "unknown"), ("dynamic", "PUT")]
    );

    // Shadowed Request must not be treated as global Request.
    assert!(
        !visitor
            .fetches
            .iter()
            .any(|f| f.path == "/api/shadowed-req"),
        "shadowed Request must not resolve /api/shadowed-req"
    );

    // Untraceable Request inputs report unknown unless init sets method;
    // URL strings, URL objects, and shadowed `type Request = string` stay GET.
    let req_inputs: Vec<(&str, &str)> = visitor
        .fetches
        .iter()
        .filter(|f| {
            matches!(
                f.raw_path.as_str(),
                "letReq"
                    | "varReq"
                    | "cloneSource.clone()"
                    | "req"
                    | "reqInfo"
                    | "urlObj"
                    | "urlStr"
                    | "new URL(\"/api/url-obj\", location.origin)"
                    | "buildInput() as Request"
            )
        })
        .map(|f| (f.raw_path.as_str(), f.method.as_str()))
        .collect();
    assert_eq!(
        req_inputs,
        vec![
            ("letReq", "unknown"),
            ("letReq", "PUT"),
            ("varReq", "unknown"),
            ("cloneSource.clone()", "unknown"),
            ("cloneSource.clone()", "PATCH"),
            ("req", "unknown"),
            ("req", "unknown"),
            ("req", "DELETE"),
            ("reqInfo", "unknown"),
            ("urlObj", "GET"),
            ("urlStr", "GET"),
            ("new URL(\"/api/url-obj\", location.origin)", "GET"),
            ("buildInput() as Request", "unknown"),
            ("buildInput() as Request", "PUT"),
            ("req", "GET"),
        ]
    );
}

const COVERAGE_STATIC_CASES: &[(&str, Option<&str>)] = &[
    ("/api/static-tpl", Some("PUT")),
    ("/api/global-req", Some("POST")),
    ("/api/spread-or", None),
    ("/api/spread-coalesce", None),
    ("/api/void-method", Some("GET")),
    ("/api/num-key", Some("PATCH")),
    ("/api/rest-param", None),
    ("/api/exported-later", None),
    ("/api/cond-opts-fn", Some("POST")),
    ("/api/arrow-block", Some("PUT")),
    ("/api/for-loop", Some("GET")),
    ("/api/for-in", None),
    ("/api/for-of", None),
    ("/api/catch-err", None),
    ("/api/switch-case", Some("DELETE")),
    ("/api/static-block", Some("PATCH")),
];

#[test]
fn fetch_method_covers_request_urls_and_scopes() {
    let source = fixture_source("coverage_edges.ts");
    let calls = extract_http_calls(&source, &["/api/"]);
    let actual_calls: Vec<(&str, Option<&str>)> = calls
        .iter()
        .map(|call| (call.path.as_str(), call.method.as_deref()))
        .collect();
    assert_eq!(actual_calls, COVERAGE_STATIC_CASES);

    let refs = extract_route_refs(&source, "coverage_edges.ts");
    let actual_refs: Vec<(&str, Option<&str>)> = refs
        .iter()
        .filter(|r| {
            !matches!(
                r.pattern.as_str(),
                "/api/tpl-:param" | "/api/origin" | "/api/win-:param"
            )
        })
        .map(|r| (r.pattern.as_str(), r.method.as_deref()))
        .collect();
    assert_eq!(actual_refs, COVERAGE_STATIC_CASES);
    let url_refs: Vec<(&str, Option<&str>)> = refs
        .iter()
        .filter(|r| {
            matches!(
                r.pattern.as_str(),
                "/api/tpl-:param" | "/api/origin" | "/api/win-:param"
            )
        })
        .map(|r| (r.pattern.as_str(), r.method.as_deref()))
        .collect();
    assert_eq!(
        url_refs,
        vec![
            ("/api/tpl-:param", Some("POST")),
            ("/api/origin", Some("PATCH")),
            ("/api/win-:param", Some("DELETE")),
        ]
    );

    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    let mut visitor = FetchVisitor::new(&source, "coverage_edges.ts", false, false);
    visitor.visit_program(&parsed.program);
    let dynamic_reqs: Vec<(&str, &str, &str)> = visitor
        .fetches
        .iter()
        .filter(|f| {
            matches!(
                f.raw_path.as_str(),
                "`/api/tpl-${id}`" | "originReq" | "winOriginReq" | "new Request()"
            )
        })
        .map(|f| (f.path.as_str(), f.raw_path.as_str(), f.method.as_str()))
        .collect();
    assert_eq!(
        dynamic_reqs,
        vec![
            ("/api/tpl-${id}", "`/api/tpl-${id}`", "POST"),
            ("dynamic", "originReq", "PATCH"),
            ("dynamic", "winOriginReq", "DELETE"),
            ("dynamic", "new Request()", "GET"),
        ]
    );
    assert!(
        !visitor
            .fetches
            .iter()
            .any(|f| f.path == "/api/shadowed-url"),
        "shadowed URL must not resolve /api/shadowed-url"
    );
}

#[test]
fn preflight_skips_scope_build_for_literal_only_fetches() {
    let literal_cases = [
        "fetch('/api/a')",
        "fetch('/api/a', { method: 'POST' })",
        "fetch('/api/a', { headers: { accept: 'application/json' } })",
        "fetch('/api/a', null)",
        "fetch('/api/a', void 0)",
        "const x = 1; console.log(x);",
    ];
    for source in literal_cases {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        assert!(
            !preflight::program_needs_fetch_scope(&parsed.program),
            "expected preflight false for: {source}"
        );
    }
    let scope_cases = [
        "const VERB = 'POST'; fetch('/api/a', { method: VERB })",
        "fetch('/api/a', opts)",
        "fetch('/api/a', { ...opts })",
        "fetch(new Request('/api/a', { method: 'POST' }))",
        "fetch(req)",
        "fetch('/api/a', undefined)",
        "fetch('/api/a', { method: flag ? 'POST' : 'PUT' })",
    ];
    for source in scope_cases {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        assert!(
            preflight::program_needs_fetch_scope(&parsed.program),
            "expected preflight true for: {source}"
        );
    }
}

#[test]
fn env_with_caller_scoping_resolves_for_lazy_and_built_modes() {
    let source = "const VERB = 'patch'; fetch('/api/x', { method: VERB });";
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    let semantic = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let semantic = &semantic.semantic;
    let oxc_ast::ast::Statement::ExpressionStatement(stmt) = &parsed.program.body[1] else {
        panic!("expected expression statement");
    };
    let oxc_ast::ast::Expression::CallExpression(call) = &stmt.expression else {
        panic!("expected call expression");
    };
    let lazy_env =
        FetchMethodEnv::from_program_with_semantic(&parsed.program, source, Some(semantic));
    let built_env =
        FetchMethodEnv::from_built_program_with_semantic(&parsed.program, source, Some(semantic));
    assert_eq!(
        extract_fetch_method(&call.arguments, &lazy_env).as_deref(),
        Some("PATCH")
    );
    assert_eq!(
        extract_fetch_method(&call.arguments, &built_env).as_deref(),
        Some("PATCH")
    );
}
