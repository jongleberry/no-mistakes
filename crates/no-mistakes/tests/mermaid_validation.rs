use no_mistakes::mermaid_validation::validate_markdown;
use std::path::PathBuf;

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../crates/no-mistakes-rules-quality/fixtures/rules/markdown-mermaid-validation")
        .join(name);
    std::fs::read_to_string(path)
        .expect("Mermaid Markdown fixture should be readable")
        // Keep control-character regressions representable in Git's text-only fixtures.
        .replace("{{FORM_FEED}}", "\u{000c}")
        .replace("{{VERTICAL_TAB}}", "\u{000b}")
}

#[test]
fn validates_supported_commonmark_fences() {
    let result = validate_markdown(&fixture("valid.md"), Some("docs/diagrams.md"));

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 5);
    assert!(result.diagnostics.is_empty());
}
