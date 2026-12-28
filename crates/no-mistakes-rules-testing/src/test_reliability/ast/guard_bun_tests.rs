use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_standard(source: &str) -> Vec<Location> {
    let path = Path::new("x.test.ts");
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    let demand = SourceDemand {
        standard_tests: true,
        ..Default::default()
    };
    super::collect(demand, source, &parsed.program, &built.semantic)
}

#[test]
fn bun_inheritance_is_not_assumed_when_options_may_override_retry() {
    for (body, want) in [
        ("test(\"x\", () => {});", true),
        ("test(\"x\", () => {}, { timeout: 1000 });", true),
        ("test(\"x\", () => {}, { retry: 0 });", false),
        (
            "const opts = { retry: 0 }; test(\"x\", () => {}, opts);",
            false,
        ),
        (
            "const opts = {}; test(\"x\", () => {}, { ...opts });",
            false,
        ),
        (
            "const key = \"timeout\"; test(\"x\", () => {}, { [key]: 1 });",
            false,
        ),
        ("test(\"x\", () => {}, { timeout() {} });", true),
        (
            "const key = \"timeout\"; test(\"x\", () => {}, { [key]() {} });",
            false,
        ),
        (
            "const parts = [{}]; test(\"x\", () => {}, ...parts);",
            false,
        ),
    ] {
        let source = format!("import {{ test }} from \"bun:test\";\n{body}\n");
        let locations = collect_standard(&source);
        let inherited = locations
            .iter()
            .any(|location| matches!(location.shape, Shape::BunDefault));
        assert_eq!(inherited, want, "{body}");
    }
}
