use super::*;
#[cfg(feature = "mermaid-validation")]
use crate::mermaid_validation::{
    tests::fixture as contract_fixture, validate_markdown, MermaidValidationDiagnosticCode,
};

fn extract_all(source: &str) -> Vec<MermaidFence> {
    extract(
        source,
        0..source.len(),
        &mut MdxExpressionScanner::default(),
    )
    .fences
}

#[test]
fn recognizes_clear_mdx_jsx_without_treating_standard_html_as_mdx() {
    for source in [
        "<DiagramCard>\n```mermaid\nflowchart TD\n```\n</DiagramCard>\n",
        "<Card value={value}>\n```mermaid\nflowchart TD\n```\n</Card>\n",
        "<>\n```mermaid\nflowchart TD\n```\n</>\n",
    ] {
        assert!(looks_like_clear_mdx_jsx(source, 0..source.len()));
    }
    for source in [
        "plain text\n",
        "<div>\n```mermaid\nflowchart TD\n```\n</div>\n",
        "<DIV>\n```mermaid\nflowchart TD\n```\n</DIV>\n",
        "<div data-template=\"{name}\">\n```mermaid\nflowchart TD\n```\n</div>\n",
        "<div data-template='{name}'>\n```mermaid\nflowchart TD\n```\n</div>\n",
    ] {
        assert!(!looks_like_clear_mdx_jsx(source, 0..source.len()));
    }
}

#[test]
fn commonmark_html_comments_end_a_paragraph_before_non_one_ordered_lists() {
    let source = "<DiagramCard>\nParagraph text.\n<!-- note -->\n2. ```mermaid\n   sequenceDiagram\n     Alice->>\n   ```\n</DiagramCard>\n";

    let fences = extract_all(source);

    assert_eq!(fences.len(), 1);
    assert_eq!(fences[0].fence_line, 4);
    assert!(fences[0].closed);
}

#[test]
fn ignores_non_fences_and_invalid_opening_delimiters() {
    for source in [
        "plain text\n",
        "    ```mermaid\nflowchart TD\n```\n",
        "\t```mermaid\nflowchart TD\n```\n",
        "``mermaid\nflowchart TD\n``\n",
        "```mermaid `title`\nflowchart TD\n```\n",
    ] {
        assert!(
            extract_all(source).is_empty(),
            "unexpected fence: {source:?}"
        );
    }
}

#[test]
fn skips_non_mermaid_fences_before_extracting_mermaid() {
    let source = "```text\n```mermaid\n```\n```mermaid\nflowchart TD\nA-->B\n```\n";

    let fences = extract_all(source);

    assert_eq!(fences.len(), 1);
    assert!(fences[0].closed);
    assert!(fences[0].content.contains("flowchart TD"));
    assert_eq!(fences[0].fence_line, 4);
}

#[test]
fn extracts_tilde_fences_with_crlf_line_endings() {
    let source = "~~~ Mermaid title=Sequence\r\nsequenceDiagram\r\nA->>B: Hi\r\n~~~~\r\n";

    let fences = extract_all(source);

    assert_eq!(fences.len(), 1);
    assert!(fences[0].closed);
    assert_eq!(fences[0].fence_offset, 0);
    assert!(fences[0].content.contains("sequenceDiagram\r\n"));
}

#[test]
fn extracts_and_normalizes_list_and_blockquote_containers() {
    let source = "<Card>\n- ```mermaid\n  flowchart TD\n  List --> Works\n  ```\n\n> ~~~mermaid\n> sequenceDiagram\n> A->>B: Works\n> ~~~\n</Card>\n";

    let fences = extract_all(source);

    assert_eq!(fences.len(), 2);
    assert_eq!(fences[0].content, "flowchart TD\nList --> Works\n");
    assert_eq!(fences[1].content, "sequenceDiagram\nA->>B: Works\n");
    assert!(fences.iter().all(|fence| fence.closed));
}

#[test]
fn extracts_fences_from_multiline_ordered_list_continuations() {
    let source = "<DiagramCard>\n10. item\n    ```mermaid\n    flowchart TD\n    List --> Works\n    ```\n</DiagramCard>\n";

    let fences = extract_all(source);

    assert_eq!(fences.len(), 1);
    assert_eq!(fences[0].fence_line, 3);
    assert_eq!(fences[0].content, "flowchart TD\nList --> Works\n");
    assert!(fences[0].closed);
}

#[test]
fn container_closers_must_preserve_the_opening_context() {
    for source in [
        "- ```mermaid\n  flowchart TD\n```\n",
        "> ```mermaid\n> flowchart TD\n```\n",
        "> ```mermaid\n> flowchart TD\n\n> ```\n",
        "- ```mermaid\n  flowchart TD\n      ```\n",
    ] {
        let fences = extract_all(source);
        assert_eq!(fences.len(), 1, "{source:?}");
        assert!(!fences[0].closed, "{source:?}");
    }
}

#[test]
fn reports_unclosed_and_over_indented_closing_fences() {
    for source in [
        "```mermaid\nflowchart TD\nA-->B",
        "```mermaid\nflowchart TD\nA-->B\n    ```\n",
        "```mermaid\nflowchart TD\nA-->B\n```\x0c\n",
        "~~~mermaid\nflowchart TD\nA-->B\n~~~\x0b\n",
    ] {
        let fences = extract_all(source);
        assert_eq!(fences.len(), 1);
        assert!(!fences[0].closed);
    }
}

#[test]
fn recognizes_only_commonmark_atx_heading_shapes() {
    for heading in [b"# heading".as_slice(), b"   ######\theading", b"##"] {
        assert!(is_atx_heading(heading), "{heading:?}");
    }
    for paragraph in [
        b"####### heading".as_slice(),
        b"#not-a-heading",
        b"    # indented code",
    ] {
        assert!(!is_atx_heading(paragraph), "{paragraph:?}");
    }
}

#[test]
fn recognizes_only_commonmark_thematic_break_shapes() {
    assert!(!is_thematic_break(b""));
    for thematic_break in [
        b"***".as_slice(),
        b" * * * ",
        b"  ---",
        b"   _ _ _ _   ",
        b"*\t*\t*\t",
    ] {
        assert!(is_thematic_break(thematic_break), "{thematic_break:?}");
    }
    for paragraph in [
        b"**".as_slice(),
        b"*-*",
        b"--- content",
        b"- - _",
        b"    ***",
    ] {
        assert!(!is_thematic_break(paragraph), "{paragraph:?}");
    }
}

#[test]
fn recognizes_setext_and_container_block_boundaries() {
    assert!(!is_setext_heading_underline(b""));
    for underline in [b"=".as_slice(), b" ===  ", b"---\t"] {
        assert!(is_setext_heading_underline(underline), "{underline:?}");
    }
    for prose in [b"= =".as_slice(), b"=-", b"=== title", b"    ==="] {
        assert!(!is_setext_heading_underline(prose), "{prose:?}");
    }

    for container in [
        b">quote".as_slice(),
        b"  > quote",
        b"- item",
        b" * item",
        b"1. item",
        b"01) item",
    ] {
        assert!(starts_block_container(container, true), "{container:?}");
    }
    assert!(!starts_block_container(b"", false));
    for prose in [
        b"    > quote".as_slice(),
        b"-",
        b"-   ",
        b"*not-a-list",
        b"2. item",
        b"1.item",
        b"1.   ",
        b"0000000001. item",
    ] {
        assert!(!starts_block_container(prose, true), "{prose:?}");
    }

    for container in [b"2. item".as_slice(), b"3)", b"-", b"-   "] {
        assert!(starts_block_container(container, false), "{container:?}");
    }
    for paragraph in [b"2. item".as_slice(), b"1.", b"-", b"-   "] {
        assert!(!starts_block_container(paragraph, true), "{paragraph:?}");
    }

    for code in [b"    code".as_slice(), b"\tcode", b" \tcode"] {
        assert!(is_indented_code(code), "{code:?}");
    }
    assert!(!is_indented_code(b"   code"));
}

#[test]
fn recognizes_link_reference_definition_block_boundaries() {
    for definition in [
        b"[guide]: /docs".as_slice(),
        b"   [guide]: <https://example.com/docs> \"Guide\"",
    ] {
        assert!(is_link_reference_definition(definition), "{definition:?}");
    }
    for paragraph in [
        b"plain text".as_slice(),
        b"[guide: /docs",
        b"[guide] /docs".as_slice(),
        b"[]: /docs",
        b"[ ]: /docs",
        b"[guide]:",
        b"[guide]: \x0c/docs",
        b"    [guide]: /docs",
        b"[guide]: <unterminated",
    ] {
        assert!(!is_link_reference_definition(paragraph), "{paragraph:?}");
    }
}

#[test]
fn paragraph_state_uses_content_inside_markdown_containers() {
    let mut in_paragraph = false;
    let mut container = None;
    update_paragraph_state(b"- prose", &mut in_paragraph, &mut container);
    assert!(in_paragraph);

    retain_paragraph_context(b"  2. ```mermaid", &mut in_paragraph, &mut container);
    update_paragraph_state(b"  2. ```mermaid", &mut in_paragraph, &mut container);
    assert!(in_paragraph);

    retain_paragraph_context(b"  - nested paragraph", &mut in_paragraph, &mut container);
    update_paragraph_state(b"  - nested paragraph", &mut in_paragraph, &mut container);
    assert!(in_paragraph);

    in_paragraph = false;
    container = None;
    update_paragraph_state(b"> prose", &mut in_paragraph, &mut container);
    assert!(in_paragraph);
    retain_paragraph_context(b"> 2. ```mermaid", &mut in_paragraph, &mut container);
    update_paragraph_state(b"> 2. ```mermaid", &mut in_paragraph, &mut container);
    assert!(in_paragraph);

    retain_paragraph_context(b"> # heading", &mut in_paragraph, &mut container);
    update_paragraph_state(b"> # heading", &mut in_paragraph, &mut container);
    assert!(!in_paragraph);

    update_paragraph_state(b"* * *", &mut in_paragraph, &mut container);
    update_paragraph_state(b"-", &mut in_paragraph, &mut container);
    assert!(!in_paragraph);
    for boundary in [
        b"    indented code".as_slice(),
        b"",
        b"<Card />",
        b"<span>inline</span>",
    ] {
        update_paragraph_state(boundary, &mut in_paragraph, &mut container);
        assert!(!in_paragraph, "{boundary:?}");
    }

    update_paragraph_state(b"Setext heading", &mut in_paragraph, &mut container);
    retain_paragraph_context(b"===", &mut in_paragraph, &mut container);
    update_paragraph_state(b"===", &mut in_paragraph, &mut container);
    assert!(!in_paragraph);

    update_paragraph_state(b"Paragraph text", &mut in_paragraph, &mut container);
    update_paragraph_state(b"[guide]: /docs", &mut in_paragraph, &mut container);
    assert!(in_paragraph);
    in_paragraph = false;
    container = None;

    update_paragraph_state(b"- nested prose", &mut in_paragraph, &mut container);
    retain_paragraph_context(b"top-level prose", &mut in_paragraph, &mut container);
    assert!(!in_paragraph);
    assert!(container.is_none());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn tabbed_list_fence_closer_uses_markdown_columns() {
    let result = validate_markdown(
        &contract_fixture("tabbed-list-valid-closer.md"),
        Some("docs/tabbed-list.md"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn list_continuation_closer_allows_container_indent_plus_three_columns() {
    let result = validate_markdown(
        &contract_fixture("list-continuation-valid-closer.md"),
        Some("docs/list-continuation.md"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn blockquote_tab_padding_uses_the_original_markdown_column() {
    let result = validate_markdown(
        &contract_fixture("blockquote-tab-padding-valid.md"),
        Some("docs/blockquote-tab.md"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn closing_fence_suffix_allows_only_spaces_and_tabs() {
    for fixture_name in [
        "unclosed-form-feed-suffix.md",
        "unclosed-mdx-vertical-tab-suffix.mdx",
    ] {
        let result = validate_markdown(&contract_fixture(fixture_name), Some(fixture_name));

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
fn validates_list_and_blockquote_fences_inside_mdx_jsx() {
    let result = validate_markdown(
        &contract_fixture("jsx-containers-valid.mdx"),
        Some("docs/containers.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 2);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn non_one_ordered_list_marker_does_not_interrupt_an_mdx_paragraph() {
    let result = validate_markdown(
        &contract_fixture("jsx-ordered-list-interruption.mdx"),
        Some("docs/list-interruption.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 0);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn non_one_ordered_list_marker_can_follow_an_mdx_atx_heading() {
    let result = validate_markdown(
        &contract_fixture("jsx-heading-ordered-list.mdx"),
        Some("docs/heading-list.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].fence_line, 3);
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn non_one_ordered_list_marker_can_follow_an_mdx_thematic_break() {
    let result = validate_markdown(
        &contract_fixture("jsx-thematic-break-ordered-list.mdx"),
        Some("docs/thematic-list.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].fence_line, 4);
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn non_one_ordered_list_markers_can_follow_other_mdx_block_boundaries() {
    let result = validate_markdown(
        &contract_fixture("jsx-block-boundary-ordered-lists.mdx"),
        Some("docs/block-boundaries.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 6);
    assert_eq!(result.diagnostics.len(), 6);
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn non_one_ordered_list_marker_can_follow_an_mdx_link_reference_definition() {
    let result = validate_markdown(
        &contract_fixture("jsx-link-reference-definition.mdx"),
        Some("docs/link-reference.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 1);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].fence_line, 3);
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn non_one_ordered_list_marker_can_follow_an_mdx_flow_jsx_boundary() {
    let result = validate_markdown(
        &contract_fixture("jsx-flow-boundary-ordered-list.mdx"),
        Some("docs/flow-boundary.mdx"),
    );

    assert!(!result.valid);
    assert_eq!(result.diagram_count, 2);
    assert_eq!(result.diagnostics.len(), 2);
    assert_eq!(
        result
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.fence_line)
            .collect::<Vec<_>>(),
        vec![4, 13]
    );
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn validates_mdx_list_lines_with_tab_overshoot() {
    let result = validate_markdown(
        &contract_fixture("mdx-tab-overshoot-valid.mdx"),
        Some("docs/tab-overshoot.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}

#[cfg(feature = "mermaid-validation")]
#[test]
fn preserves_mdx_blockquote_tab_residual_indentation() {
    let result = validate_markdown(
        &contract_fixture("mdx-blockquote-tab-residual-valid.mdx"),
        Some("docs/blockquote-tab-residual.mdx"),
    );

    assert!(result.valid, "{:#?}", result.diagnostics);
    assert_eq!(result.diagram_count, 1);
    assert!(result.diagnostics.is_empty());
}
