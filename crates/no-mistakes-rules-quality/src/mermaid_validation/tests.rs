use super::{
    extract_mermaid_fences, extract_mermaid_fences_with_mdx_html_fallback, validate_markdown,
    validate_mermaid_fences, MermaidValidationDiagnosticCode,
};
use merman_analysis::Analyzer;
use std::path::PathBuf;

pub(super) fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/rules/markdown-mermaid-validation")
        .join(name);
    std::fs::read_to_string(path)
        .expect("Mermaid Markdown fixture should be readable")
        // Keep control-character regressions representable in Git's text-only fixtures.
        .replace("{{FORM_FEED}}", "\u{000c}")
        .replace("{{VERTICAL_TAB}}", "\u{000b}")
}

#[test]
fn extracts_and_validates_supported_commonmark_fences() {
    let source = fixture("valid.md");
    let fences = extract_mermaid_fences(&source);

    assert_eq!(fences.len(), 5);
    assert_eq!(
        fences
            .iter()
            .map(|fence| fence.fence_line)
            .collect::<Vec<_>>(),
        vec![3, 8, 13, 19, 24]
    );
    assert!(fences.iter().all(|fence| fence.closed));

    let result = validate_mermaid_fences(&Analyzer::new(), &fences, "docs/diagrams.md");
    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 5);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn validates_merman_full_registry_diagram_families() {
    // Merman 0.8 defaults to no parsers; keep families beyond common diagrams enabled.
    let result = validate_markdown(&fixture("full-registry.md"), Some("docs/full-registry.md"));

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 4);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn reports_only_the_invalid_diagram_in_a_multi_diagram_document() {
    let result = validate_markdown(&fixture("multiple.md"), Some("docs/multiple.md"));

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 2);
    assert_eq!(result.diagnostics.len(), 1);
    let diagnostic = &result.diagnostics[0];
    assert_eq!(
        diagnostic.code,
        MermaidValidationDiagnosticCode::InvalidSyntax
    );
    assert_eq!(diagnostic.file, "docs/multiple.md");
    assert_eq!(diagnostic.fence_line, 8);
    assert!(diagnostic.diagram_line.is_some());
    assert!(diagnostic.diagram_column.is_some());
    assert!(diagnostic.diagram_type.is_some());
    assert!(!diagnostic.message.is_empty());
}

#[test]
fn reports_an_unclosed_fence_without_a_cascading_syntax_error() {
    let result = validate_markdown(&fixture("unclosed.md"), None);

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].code,
        MermaidValidationDiagnosticCode::UnclosedFence
    );
    assert_eq!(result.diagnostics[0].file, "<input>");
    assert_eq!(result.diagnostics[0].fence_line, 3);
    assert_eq!(result.diagnostics[0].diagram_line, None);
    assert_eq!(result.diagnostics[0].diagram_column, None);
    assert_eq!(result.diagnostics[0].diagram_type, None);
}

#[test]
fn ignores_non_mermaid_code_fences() {
    let result = validate_markdown(&fixture("ignored.md"), None);

    assert!(result.valid);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn ignores_mermaid_fence_text_inside_multiline_jsx_quoted_attributes() {
    let result = validate_markdown(
        &fixture("mdx-multiline-quoted-attribute.mdx"),
        Some("docs/quoted-attribute.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
}

#[test]
fn validates_mermaid_fences_in_multiline_jsx_list_continuations() {
    let result = validate_markdown(
        &fixture("jsx-list-continuation-invalid.mdx"),
        Some("docs/list-continuation.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].code,
        MermaidValidationDiagnosticCode::InvalidSyntax
    );
    assert_eq!(result.diagnostics[0].fence_line, 3);
}

#[test]
fn validates_mermaid_fences_after_commonmark_html_comment_boundaries() {
    let result = validate_markdown(
        &fixture("jsx-html-comment-ordered-list.mdx"),
        Some("docs/html-comment-ordered-list.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].code,
        MermaidValidationDiagnosticCode::InvalidSyntax
    );
    assert_eq!(result.diagnostics[0].fence_line, 4);
}

#[test]
fn normalizes_mdx_fence_indentation_before_validation() {
    let fences =
        extract_mermaid_fences_with_mdx_html_fallback(&fixture("mdx-indented-fence-valid.mdx"));

    assert_eq!(fences.len(), 1);
    assert_eq!(fences[0].content, "mindmap\n  root((Root))\n    Child\n");
}

#[test]
fn resumes_after_mdx_template_literal_interpolations() {
    let result = validate_markdown(
        &fixture("mdx-template-interpolation-valid.mdx"),
        Some("docs/template-interpolation.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn reports_final_diagram_after_indented_mdx_module_and_expression_templates() {
    for (fixture_name, expected_line) in [
        ("mdx-esm-indented-template.mdx", 37),
        ("mdx-esm-indented-siblings.mdx", 40),
        ("mdx-esm-indented-glob.mdx", 28),
        ("mdx-esm-indented-comment-continuation.mdx", 91),
    ] {
        let content = fixture(fixture_name);
        for file in [Some(fixture_name), None] {
            let result = validate_markdown(&content, file);
            assert!(!result.valid, "{fixture_name} ({file:?})");
            assert_eq!(
                result.diagram_count, 1,
                "{fixture_name} ({file:?}): {:#?}",
                result.diagnostics
            );
            assert_eq!(
                result.diagnostics.len(),
                1,
                "{fixture_name} ({file:?}): {:#?}",
                result.diagnostics
            );
            assert_eq!(
                result.diagnostics[0].code,
                MermaidValidationDiagnosticCode::InvalidSyntax,
                "{fixture_name} ({file:?})"
            );
            assert_eq!(
                result.diagnostics[0].fence_line, expected_line,
                "{fixture_name} ({file:?}): {:#?}",
                result.diagnostics
            );
        }
    }

    let control = validate_markdown(&fixture("automatic-quoted-export-control.md"), None);
    assert!(!control.valid);
    assert_eq!(control.diagram_count, 1, "{:#?}", control.diagnostics);
    assert_eq!(control.diagnostics.len(), 1, "{:#?}", control.diagnostics);
    assert_eq!(control.diagnostics[0].fence_line, 8);

    let comment_controls = fixture("mdx-esm-indented-comment-controls.mdx");
    for file in [Some("mdx-esm-indented-comment-controls.mdx"), None] {
        let result = validate_markdown(&comment_controls, file);
        assert!(!result.valid, "{file:?}");
        let lines = result
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.fence_line)
            .collect::<Vec<_>>();
        assert_eq!(
            lines,
            vec![5, 14, 24, 34],
            "{file:?}: {:#?}",
            result.diagnostics
        );
    }
}

#[test]
fn invalid_diagram_reports_the_authored_filename_and_diagram_position() {
    let result = validate_markdown(&fixture("multiple.md"), Some("docs/multiple.md"));

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 2);
    assert_eq!(result.diagnostics.len(), 1);
    let diagnostic = &result.diagnostics[0];
    assert_eq!(
        diagnostic.code,
        MermaidValidationDiagnosticCode::InvalidSyntax
    );
    assert_eq!(diagnostic.file, "docs/multiple.md");
    assert_eq!(diagnostic.fence_line, 8);
    assert!(diagnostic.diagram_line.is_some());
    assert!(diagnostic.diagram_column.is_some());
    assert!(diagnostic.diagram_type.is_some());
    assert!(!diagnostic.message.is_empty());
}

#[test]
fn unclosed_fence_reports_its_markdown_line_without_a_diagram_position() {
    let result = validate_markdown(&fixture("unclosed.md"), None);

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].code,
        MermaidValidationDiagnosticCode::UnclosedFence
    );
    assert_eq!(result.diagnostics[0].file, "<input>");
    assert_eq!(result.diagnostics[0].fence_line, 3);
    assert_eq!(result.diagnostics[0].diagram_line, None);
    assert_eq!(result.diagnostics[0].diagram_column, None);
    assert_eq!(result.diagnostics[0].diagram_type, None);
}

#[test]
fn tab_indented_fence_does_not_close_a_top_level_block() {
    let result = validate_markdown(
        &fixture("unclosed-tab-indented.md"),
        Some("docs/tab-indented.md"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    let diagnostic = &result.diagnostics[0];
    assert_eq!(
        diagnostic.code,
        MermaidValidationDiagnosticCode::UnclosedFence
    );
    assert_eq!(diagnostic.file, "docs/tab-indented.md");
    assert_eq!(diagnostic.fence_line, 3);
    assert_eq!(diagnostic.diagram_line, None);
    assert_eq!(diagnostic.diagram_column, None);
    assert_eq!(diagnostic.diagram_type, None);
}

#[test]
fn closing_fences_require_the_opening_blockquote_depth() {
    for fixture_name in [
        "unclosed-top-level-quoted-closer.md",
        "unclosed-blockquote-wrong-depth.md",
    ] {
        let result = validate_markdown(&fixture(fixture_name), Some(fixture_name));

        assert!(!result.valid, "{fixture_name}");
        assert_eq!(result.diagram_count, 1, "{fixture_name}");
        assert_eq!(result.diagnostics.len(), 1, "{fixture_name}");
        assert_eq!(
            result.diagnostics[0].code,
            MermaidValidationDiagnosticCode::UnclosedFence,
            "{fixture_name}"
        );
        assert_eq!(result.diagnostics[0].fence_line, 3, "{fixture_name}");
        assert_eq!(result.diagnostics[0].diagram_line, None, "{fixture_name}");
    }
}

#[test]
fn validates_a_fence_directly_inside_mdx_jsx() {
    let result = validate_markdown(
        &fixture("jsx-adjacent-invalid.mdx"),
        Some("docs/component.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].code,
        MermaidValidationDiagnosticCode::InvalidSyntax
    );
    assert_eq!(result.diagnostics[0].file, "docs/component.mdx");
    assert_eq!(result.diagnostics[0].fence_line, 4);
}

#[test]
fn validates_an_mdx_jsx_fence_split_across_html_block_ranges() {
    for file in [Some("docs/blank-line.mdx"), None] {
        let result = validate_markdown(&fixture("jsx-blank-line-valid.mdx"), file);

        assert!(result.valid, "{file:?}: {:#?}", result.diagnostics);
        assert_eq!(result.diagram_count, 1, "{file:?}");
        assert!(result.diagnostics.is_empty(), "{file:?}");
    }
}

#[test]
fn resumes_after_a_non_mermaid_mdx_fence_split_across_html_ranges() {
    let result = validate_markdown(
        &fixture("jsx-non-mermaid-blank-line.mdx"),
        Some("docs/non-mermaid-first.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].fence_line, 8);
}

#[test]
fn omitted_file_auto_detects_a_fence_inside_clear_mdx_jsx() {
    let result = validate_markdown(&fixture("jsx-adjacent-invalid.mdx"), None);

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].code,
        MermaidValidationDiagnosticCode::InvalidSyntax
    );
    assert_eq!(result.diagnostics[0].file, "<input>");
    assert_eq!(result.diagnostics[0].fence_line, 4);
}

#[test]
fn omitted_file_preserves_standard_markdown_html_block_semantics() {
    let result = validate_markdown(&fixture("standard-html-block.md"), None);

    assert!(result.valid);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}

#[test]
fn omitted_file_ignores_braces_inside_quoted_standard_html_attributes() {
    let result = validate_markdown(&fixture("standard-html-quoted-braces.md"), None);

    assert!(result.valid);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}
