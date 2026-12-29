use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::path::Path;

#[test]
fn imported_options_require_write_syntax_before_semantic_analysis() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/playwright-option-read/fixture");
    for (file, expected) in [
        ("read.ts", false),
        ("assign.ts", true),
        ("delete.ts", true),
        ("reflect.ts", true),
        ("object.ts", true),
    ] {
        let source = std::fs::read_to_string(root.join(file)).expect("saved fixture");
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty());
        assert_eq!(super::has_options(&parsed.program), expected, "{file}");
    }
}

#[test]
fn fixture_writes_to_imports_always_pass_the_syntax_gate() {
    use no_mistakes_playwright::playwright_urls::option_writes;
    use oxc_semantic::SemanticBuilder;

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/codebase-analysis");
    for (case, names) in [
        (
            "playwright-option-helper",
            &["call.ts", "alias.ts", "spread.ts"][..],
        ),
        (
            "playwright-option-read",
            &["assign.ts", "delete.ts", "reflect.ts", "object.ts"][..],
        ),
    ] {
        for name in names {
            let file = root.join(case).join("fixture").join(name);
            let source = std::fs::read_to_string(file).expect("saved writer");
            let allocator = Allocator::default();
            let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
            assert!(parsed.diagnostics.is_empty());
            let program = &parsed.program;
            let built = SemanticBuilder::new().build(program);
            let scope = built.semantic.scoping();
            let writes = option_writes(program, scope, |_| false);
            assert!(
                writes
                    .keys()
                    .any(|(id, _)| scope.symbol_flags(*id).is_import()),
                "{name}"
            );
            assert!(super::has_options(program), "{name}");
        }
    }
}
