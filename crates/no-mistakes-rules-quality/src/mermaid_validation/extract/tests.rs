#[cfg(feature = "mermaid-validation")]
use super::super::{validate_markdown, MermaidValidationDiagnosticCode};
use super::*;
use std::path::PathBuf;

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("fixtures/rules/markdown-mermaid-validation")
            .join(name),
    )
    .expect("Mermaid Markdown fixture should be readable")
}

#[test]
fn delimiter_and_line_helpers_cover_non_fence_and_crlf_edges() {
    assert!(opening_delimiter("plain text", usize::MAX, false).is_none());
    assert!(opening_delimiter("`` mermaid", 0, false).is_none());
    assert!(opening_delimiter("```text\n", 0, false).is_none());
    assert_eq!(line_number("one\r\ntwo\rthree", usize::MAX), 3);

    let source = "plain text";
    let mut collector = MermaidFenceCollector::new(source);
    collector.observe(
        &Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced("mermaid".into()))),
        0..0,
    );
    assert!(collector.finish().is_empty());
}

#[test]
fn opening_delimiter_measures_tabbed_list_prefix_in_markdown_columns() {
    let delimiter = opening_delimiter("-\t~~~mermaid\n", 0, true).expect("Mermaid fence delimiter");

    assert_eq!(delimiter.container_indent, 4);
}

#[test]
fn opening_delimiter_retains_whitespace_indent_for_list_continuations() {
    let source = "  ```mermaid\n";

    assert_eq!(
        opening_delimiter(source, 0, true)
            .expect("list Mermaid fence delimiter")
            .container_indent,
        2
    );
    assert_eq!(
        opening_delimiter(source, 0, false)
            .expect("top-level Mermaid fence delimiter")
            .container_indent,
        0
    );
}

#[test]
fn overlapping_mdx_code_block_reuses_already_scanned_source() {
    let source = fixture("mdx-expression-fence-text.mdx");
    let mermaid_at = source
        .find("```mermaid")
        .expect("saved fixture keeps a real Mermaid fence");
    let mut collector = MermaidFenceCollector::new_with_mdx_html_fallback(&source);
    collector.observe(&Event::Start(Tag::HtmlBlock), 0..mermaid_at);
    assert!(
        collector.recover_overlapping_mdx_code_block(mermaid_at - 1..source.len()),
        "a later code-block range must overlap the already-scanned MDX prefix"
    );
    assert!(
        !collector.recover_overlapping_mdx_code_block(source.len()..source.len()),
        "a range at the scanned end is not overlapping"
    );
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn overlapping_mdx_document_reports_the_saved_fence_once() {
    // The overlap predicate only returns a boolean. This parsed document must
    // still report the real fence once and ignore the tilde fence in the
    // JavaScript template. The wrapper exists only with mermaid-validation,
    // and the no-default-features lib tests still compile this module.
    let source = fixture("mdx-expression-fence-text.mdx");
    let mermaid_at = source
        .find("```mermaid")
        .expect("saved fixture keeps a real Mermaid fence");
    let fences = super::extract_mermaid_fences_with_mdx_html_fallback(&source);
    assert_eq!(
        fences.len(),
        1,
        "the real Mermaid fence is reported once: {fences:?}"
    );
    assert_eq!(fences[0].fence_offset, mermaid_at);
    assert_eq!(
        fences[0].fence_line,
        super::line_number(&source, mermaid_at)
    );
    assert!(fences[0].closed, "{fences:?}");
    assert!(
        fences[0].content.contains("Parsed --> Diagram"),
        "illustrative tilde fence must not replace the real diagram: {}",
        fences[0].content
    );
}

#[test]
fn overlapping_recovery_records_the_fence_it_scans() {
    // The saved document starts with a newline, so the scanned prefix is only
    // that newline and recovery's extract starts on the fence. Dropping the
    // extracted fences leaves this empty.
    let source = fixture("overlapping-recovery-fence.mdx");
    let fence_at = source
        .find("```mermaid")
        .expect("fence starts after the scanned newline");
    let mut collector = MermaidFenceCollector::new_with_mdx_html_fallback(&source);
    collector.observe(&Event::Start(Tag::HtmlBlock), 0..fence_at);
    assert!(
        collector.recover_overlapping_mdx_code_block(0..source.len()),
        "the code block starts inside the already scanned prefix"
    );
    let fences = collector.finish();
    assert_eq!(fences.len(), 1, "{fences:?}");
    assert_eq!(fences[0].fence_offset, fence_at);
    assert_eq!(fences[0].fence_line, super::line_number(&source, fence_at));
    assert!(fences[0].closed, "{fences:?}");
    assert!(
        fences[0].content.contains("Parsed --> Diagram"),
        "{}",
        fences[0].content
    );
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn ignores_fence_like_text_inside_an_mdx_javascript_expression() {
    for file in [Some("docs/expression.mdx"), None] {
        let result = validate_markdown(
            &super::super::tests::fixture("mdx-expression-fence-text.mdx"),
            file,
        );

        assert!(result.valid, "{file:?}: {:#?}", result.diagnostics);
        assert_eq!(result.diagram_count, 1, "{file:?}");
        assert!(result.diagnostics.is_empty(), "{file:?}");
    }
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn ignores_fence_text_in_mdx_container_paragraphs() {
    let result = validate_markdown(
        &super::super::tests::fixture("mdx-container-paragraph-fence-text.mdx"),
        Some("docs/container-paragraph.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn ignores_fence_text_in_multiline_commonmark_code_spans() {
    let result = validate_markdown(
        &super::super::tests::fixture("mdx-multiline-code-span-fence-text.mdx"),
        Some("docs/code-span.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn closes_multiline_commonmark_code_spans_after_a_backslash() {
    let result = validate_markdown(
        &super::super::tests::fixture("mdx-backslash-before-code-span-closer.mdx"),
        Some("docs/code-span-backslash.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn ignores_fence_like_text_inside_top_level_mdx_code_regions() {
    let file = Some("docs/top-level-code.mdx");
    let result = validate_markdown(
        &super::super::tests::fixture("mdx-top-level-code-regions.mdx"),
        file,
    );

    assert!(result.valid, "{file:?}: {:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1, "{file:?}");
    assert!(result.diagnostics.is_empty(), "{file:?}");
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn ignores_fence_like_text_after_an_esm_leading_continuation() {
    let result = validate_markdown(
        &super::super::tests::fixture("mdx-esm-leading-continuation.mdx"),
        Some("docs/esm-continuation.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn handles_mdx_expression_boundaries_and_esm_comments() {
    for fixture_name in [
        "mdx-escaped-expression-brace.mdx",
        "mdx-same-line-expressions.mdx",
        "mdx-esm-trailing-comments.mdx",
    ] {
        let file = Some(fixture_name);
        let result = validate_markdown(&super::super::tests::fixture(fixture_name), file);

        assert!(
            result.valid,
            "{fixture_name} ({file:?}): {:#?}",
            result.diagnostics
        );
        assert_eq!(result.diagram_count, 1, "{fixture_name} ({file:?})");
    }
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn finds_mermaid_after_mdx_unicode_identifier_division() {
    let result = validate_markdown(
        &super::super::tests::fixture("mdx-unicode-identifier-division.mdx"),
        Some("docs/unicode-identifier-division.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn automatic_mode_preserves_commonmark_until_clear_mdx_is_detected() {
    let result = validate_markdown(
        &super::super::tests::fixture("automatic-commonmark-unmatched-brace.md"),
        None,
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);

    let mdx = validate_markdown(
        &super::super::tests::fixture("mdx-expression-fence-text.mdx"),
        None,
    );
    assert!(mdx.valid, "{:#?}", mdx.diagnostics);
    assert_eq!(mdx.diagram_count, 1);
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn finds_mermaid_after_nested_jsx_with_apostrophes_in_text() {
    for file in [Some("docs/nested-jsx.mdx"), None] {
        let result = validate_markdown(
            &super::super::tests::fixture("mdx-expression-nested-jsx.mdx"),
            file,
        );

        assert!(result.valid, "{file:?}: {:#?}", result.diagnostics);
        assert_eq!(result.diagram_count, 1, "{file:?}");
    }
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn markdown_file_does_not_enable_mdx_jsx_recovery() {
    let result = validate_markdown(
        &super::super::tests::fixture("jsx-adjacent-invalid.mdx"),
        Some("docs/component.md"),
    );

    assert!(result.valid);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn ignores_non_mermaid_code_fences() {
    let result = validate_markdown(&super::super::tests::fixture("ignored.md"), None);

    assert!(result.valid);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn container_blank_lines_allow_only_spaces_and_tabs() {
    for fixture_name in [
        "unclosed-mdx-form-feed-container-blank.mdx",
        "unclosed-mdx-vertical-tab-container-blank.mdx",
    ] {
        let result = validate_markdown(
            &super::super::tests::fixture(fixture_name),
            Some(fixture_name),
        );

        assert!(!result.valid, "{fixture_name}");
        assert_eq!(result.diagram_count, 1, "{fixture_name}");
        assert_eq!(result.diagnostics.len(), 1, "{fixture_name}");
        assert_eq!(
            result.diagnostics[0].code,
            MermaidValidationDiagnosticCode::UnclosedFence,
            "{fixture_name}"
        );
    }
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn unmarked_blank_line_ends_an_mdx_blockquote_fence() {
    let result = validate_markdown(
        &super::super::tests::fixture("unclosed-mdx-blockquote-unmarked-blank.mdx"),
        Some("docs/blockquote-unmarked-blank.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(
        result.diagnostics[0].code,
        MermaidValidationDiagnosticCode::UnclosedFence
    );
    assert_eq!(result.diagnostics[0].fence_line, 4);
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn validates_interleaved_container_fences_inside_mdx_jsx() {
    let result = validate_markdown(
        &super::super::tests::fixture("jsx-interleaved-containers-valid.mdx"),
        Some("docs/interleaved-containers.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 2);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn ignores_mdx_fence_text_after_overwide_list_padding() {
    let result = validate_markdown(
        &super::super::tests::fixture("mdx-overwide-list-padding-ignored.mdx"),
        Some("docs/overwide-list-padding.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn strips_mdx_opening_fence_indentation_from_body_lines() {
    let result = validate_markdown(
        &super::super::tests::fixture("mdx-indented-fence-valid.mdx"),
        Some("docs/indented-fence.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}
