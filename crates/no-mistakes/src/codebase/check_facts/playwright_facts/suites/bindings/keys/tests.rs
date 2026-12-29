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
