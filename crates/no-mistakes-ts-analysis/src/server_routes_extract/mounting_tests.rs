use super::extract::extract_program;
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
