use super::continuation::{
    leading_esm_continuation as classify_esm_continuation, LeadingContinuation,
};
use super::*;

#[test]
fn tracks_nested_expressions_without_counting_literal_or_comment_braces() {
    let mut scanner = MdxExpressionScanner::default();

    scanner.observe_line(b"{ nested: { value: '}' }, quoted: \"}\\\"\", template: `}`,");
    assert!(scanner.is_inside_expression());
    scanner.observe_line(b"/* } */ // }");
    assert!(scanner.is_inside_expression());
    scanner.observe_line(b"}");
    assert!(!scanner.is_inside_expression());
}

#[test]
fn keeps_multiline_literals_and_comments_inside_the_expression() {
    for lines in [
        &[b"{'first\\".as_slice(), b"line}'", b"}"][..],
        &[b"{\"first\\".as_slice(), b"line}\"", b"}"][..],
        &[b"{`first\\".as_slice(), b"line}`", b"}"][..],
        &[b"{/* first".as_slice(), b"} */", b"}"][..],
    ] {
        let mut scanner = MdxExpressionScanner::default();
        for line in &lines[..lines.len() - 1] {
            scanner.observe_line(line);
            assert!(scanner.is_inside_expression());
        }
        scanner.observe_line(lines[lines.len() - 1]);
        assert!(!scanner.is_inside_expression());
    }
}

#[test]
fn scans_template_interpolations_as_javascript_before_resuming_the_template() {
    for expression in [
        b"{`label ${\"a`b\"}`}".as_slice(),
        b"{`label ${ { nested: `value ${'}'}` } }`}".as_slice(),
        b"{`escaped \\` backtick`}".as_slice(),
    ] {
        let mut scanner = MdxExpressionScanner::default();

        scanner.observe_line(expression);

        assert!(
            !scanner.is_masking_markdown(),
            "template interpolation did not close: {expression:?}"
        );
        assert!(scanner.template_resume_depths.is_empty(), "{expression:?}");
    }
}

#[test]
fn stops_gap_scanning_when_the_active_expression_closes() {
    let mut scanner = MdxExpressionScanner::default();

    scanner.observe_line(b"{`");
    scanner.observe_source(b"still inside the template\n`} then Markdown `literal { brace`");

    assert!(!scanner.is_inside_expression());
}

#[test]
fn ignores_braces_inside_regex_literals() {
    for expression in [
        b"{/[{]/.test(value)}".as_slice(),
        b"{/\\}/g.test(value)}",
        b"{return /[}]/i}",
        b"{condition ? /{/ : /}/}",
    ] {
        let mut scanner = MdxExpressionScanner::default();
        scanner.observe_line(expression);
        assert!(!scanner.is_inside_expression(), "{expression:?}");
    }

    // JavaScript regex literals cannot cross a raw newline; recover so one
    // malformed line cannot mask every later Markdown fence.
    let mut scanner = MdxExpressionScanner::default();
    scanner.observe_line(b"{/[{]");
    assert!(scanner.is_inside_expression());
    scanner.observe_line(b"}");
    assert!(!scanner.is_inside_expression());
}

#[test]
fn distinguishes_division_from_regex_literals() {
    for expression in [
        b"{value / divisor + ({ nested: 1 }).nested}".as_slice(),
        b"{value++ / divisor}",
        b"{value-- / divisor}",
    ] {
        let mut scanner = MdxExpressionScanner::default();

        scanner.observe_line(expression);

        assert!(!scanner.is_inside_expression(), "{expression:?}");
    }
}

#[test]
fn treats_unicode_identifiers_as_division_operands() {
    for expression in ["{π / 2}", "{变量 / 2}", "{café / 2}"] {
        let mut scanner = MdxExpressionScanner::default();

        scanner.observe_line(expression.as_bytes());

        assert!(!scanner.is_inside_expression(), "{expression}");
    }
}

#[test]
fn discovers_top_level_expressions_and_esm_regions() {
    for lines in [
        &[b"{".as_slice(), b"  `~~~mermaid", b"invalid", b"~~~`", b"}"][..],
        &[
            b"\xef\xbb\xbfexport const example =".as_slice(),
            b"`",
            b"~~~mermaid",
            b"invalid",
            b"~~~`;",
        ][..],
        &[
            b"import {".as_slice(),
            b"  example",
            b"} from './example.js'",
        ][..],
        &[b"export const values = (".as_slice(), b"  [example]", b")"][..],
    ] {
        let mut scanner = MdxExpressionScanner::default();
        for line in &lines[..lines.len() - 1] {
            scanner.observe_source(line);
            assert!(scanner.is_inside_expression(), "{line:?}");
        }
        scanner.observe_source(lines[lines.len() - 1]);
        scanner.resolve_deferred_esm_before_markdown("# Markdown resumes", 0);
        assert!(!scanner.is_inside_expression(), "{lines:?}");
    }

    let mut scanner = MdxExpressionScanner::default();
    scanner.observe_source(b"important prose\nexported value\n");
    assert!(!scanner.is_inside_expression());
}

#[test]
fn masks_multiline_jsx_quoted_attributes() {
    let mut scanner = MdxExpressionScanner::default();

    scanner.observe_line(b"<DiagramCard description=\"");
    assert!(scanner.is_masking_markdown());
    scanner.observe_line(b"```mermaid");
    assert!(scanner.is_masking_markdown());
    scanner.observe_line(b"\" />");
    assert!(!scanner.is_masking_markdown());
    assert!(!scanner.jsx_opening);
}

#[test]
fn ignores_markdown_escaped_braces_outside_expressions() {
    let mut scanner = MdxExpressionScanner::default();

    scanner.observe_source(br"prose \{ is not JavaScript");
    assert!(!scanner.is_inside_expression());
    scanner.observe_source(br"prose \\{");
    assert!(scanner.is_inside_expression());
}

#[test]
fn resumes_at_another_expression_on_the_same_line() {
    let mut scanner = MdxExpressionScanner::default();

    scanner.observe_line(b"{");
    scanner.observe_source(b"true} {`");
    assert!(scanner.is_inside_expression());
}

#[test]
fn esm_continuation_uses_the_last_token_before_trailing_comments() {
    for lines in [
        &[b"export const value = // why".as_slice(), b"  example"][..],
        &[b"export const value = /* why */".as_slice(), b"  example"][..],
    ] {
        let mut scanner = MdxExpressionScanner::default();
        scanner.observe_line(lines[0]);
        assert!(scanner.is_inside_expression(), "{lines:?}");
        scanner.observe_line(lines[1]);
        scanner.resolve_deferred_esm(b"```mermaid");
        assert!(!scanner.is_inside_expression(), "{lines:?}");
    }

    let mut scanner = MdxExpressionScanner::default();
    scanner.observe_line(b"export const value = example /* done */");
    scanner.resolve_deferred_esm(b"```mermaid");
    assert!(!scanner.is_inside_expression());
}

#[test]
fn esm_detection_requires_a_declaration_delimiter() {
    for declaration in [
        b"export { value }".as_slice(),
        b"export*from 'module'",
        b"import\"module\"",
        b"import/* note */{ value }",
    ] {
        assert!(starts_esm_statement(declaration), "{declaration:?}");
    }
    for prose in [
        b"export:".as_slice(),
        b"import:",
        b"export.value",
        b"import.meta",
        b"export\"module\"",
    ] {
        assert!(!starts_esm_statement(prose), "{prose:?}");
    }
}

#[test]
fn incomplete_export_default_keeps_esm_masked_across_lines() {
    let mut scanner = MdxExpressionScanner::default();

    scanner.observe_line(b"export default");
    assert!(scanner.is_inside_expression());
    scanner.observe_line(b"  /* expression follows */");
    assert!(scanner.is_inside_expression());
    scanner.observe_line(b"  String.raw`");
    assert!(scanner.is_inside_expression());
    scanner.observe_line(b"value`; ");
    scanner.resolve_deferred_esm(b"```mermaid");
    assert!(!scanner.is_inside_expression());
}

fn leading_esm_continuation(line: &[u8]) -> LeadingContinuation {
    classify_esm_continuation(line, false)
}

#[test]
fn only_pending_top_level_conditionals_accept_leading_colons() {
    let mut nested = MdxExpressionScanner::default();
    nested.observe_source(b"export const view = first ? second ? <Widget />\n  : null\n");
    nested.observe_source(b"  /* alternate */ : String.raw`\n");
    nested.resolve_deferred_esm(b"~~~mermaid");
    assert!(nested.is_masking_markdown());
    nested.observe_source(b"`\n");
    nested.resolve_deferred_esm(b"~~~mermaid");
    assert!(!nested.is_masking_markdown());

    for source in [
        b"export const view = props?.view ?? <Widget />\n".as_slice(),
        b"export const view = show ? <Widget /> : null\n",
        b"export const view = (show ? <Widget /> : null)\n",
    ] {
        let mut scanner = MdxExpressionScanner::default();
        scanner.observe_source(source);
        scanner.resolve_deferred_esm(b"  : no pending condition");
        assert!(!scanner.is_masking_markdown(), "{source:?}");
    }

    let mut incomplete = MdxExpressionScanner::default();
    incomplete.observe_source(b"export const view = show ? <Widget />\n");
    incomplete.resolve_deferred_esm(b"~~~mermaid");
    assert!(!incomplete.is_masking_markdown());
}

#[test]
fn member_keywords_remain_operands_across_comments_and_optional_access() {
    for source in [
        b"{counts. /* comment */ new<limit}".as_slice(),
        b"{counts?.\nnew<limit}",
        b"{[...await <Widget />]}",
        b"export const views = [...await <Widget />]\n",
    ] {
        let mut scanner = MdxExpressionScanner::default();
        scanner.observe_source(source);
        scanner.resolve_deferred_esm(b"~~~mermaid");
        assert!(!scanner.is_masking_markdown(), "{source:?}");
    }
}

#[test]
fn keeps_esm_active_for_a_next_line_leading_continuation() {
    let mut scanner = MdxExpressionScanner::default();

    scanner.observe_source(b"export default formatter\n");
    assert!(scanner.is_inside_expression());
    scanner.observe_source(b"// continuation follows\n  .render(String.raw`\n");
    assert!(scanner.is_inside_expression());
    scanner.observe_source(b"fence-like text\n  `)\n");
    assert!(scanner.is_inside_expression());
    scanner.resolve_deferred_esm_before_markdown("```mermaid", 0);
    assert!(!scanner.is_inside_expression());
}

#[test]
fn finds_unescaped_mdx_regions_after_expression_closures() {
    assert_eq!(markdown_escape_end(b"plain", 0), None);
    assert_eq!(markdown_escape_end(br"\{", 0), Some(2));
    assert_eq!(markdown_escape_end(br"\\{", 0), Some(2));

    assert_eq!(next_mdx_region_start(b" prose {value}", 0), Some(7));
    assert_eq!(next_mdx_region_start(br" \{ prose", 0), None);
    assert_eq!(next_mdx_region_start(b" prose <Card>", 0), Some(7));
    assert_eq!(
        next_mdx_region_start(b" `literal { brace` {value}", 0),
        Some(19)
    );
    assert_eq!(next_mdx_region_start(b" `literal { brace", 0), None);
    assert_eq!(next_mdx_region_start(b" prose only", 0), None);
}

#[test]
fn tracks_nested_jsx_and_ignores_apostrophes_in_jsx_text() {
    for source in [
        b"{\n<Card value={value}>\n<span>It's ready</span>\n{ready && <strong>Agent's ready</strong>}\n</Card>\n}".as_slice(),
        b"{<Card><Icon /></Card>}",
        b"{<>It's ready</>}",
        b"export const view = <span>It's ready</span>;",
    ] {
        let mut scanner = MdxExpressionScanner::default();
        scanner.observe_source(source);
        scanner.resolve_deferred_esm_before_markdown("# Markdown resumes", 0);

        assert!(!scanner.is_masking_markdown(), "{source:?}");
        assert_eq!(scanner.depth, 0, "{source:?}");
        assert_eq!(scanner.jsx_expression_root_depth, None, "{source:?}");
        assert_eq!(scanner.jsx_element_depth, 0, "{source:?}");
    }
}

#[test]
fn distinguishes_tagged_templates_from_markdown_fence_runs() {
    for continuation in [b"`template".as_slice(), b"``"] {
        assert!(matches!(
            leading_esm_continuation(continuation),
            LeadingContinuation::Continue
        ));
    }
    assert!(matches!(
        leading_esm_continuation(b"```mermaid"),
        LeadingContinuation::End
    ));
    for continuation in [
        b"!== String.raw`".as_slice(),
        b"!= expected",
        b"instanceof Error",
    ] {
        assert!(matches!(
            leading_esm_continuation(continuation),
            LeadingContinuation::Continue
        ));
    }
    for non_continuation in [b"![alt](image.png)".as_slice(), b"instanceofHelper"] {
        assert!(matches!(
            leading_esm_continuation(non_continuation),
            LeadingContinuation::End
        ));
    }
    assert!(matches!(
        leading_esm_continuation(b"  /* inline */ !== expected"),
        LeadingContinuation::Continue
    ));
}

#[test]
fn classifies_same_line_closed_block_comment_suffixes() {
    for prose in [
        b"/* example */ shows JavaScript's block comment syntax.".as_slice(),
        b"/* first */ /* second */ explains JavaScript's comment syntax.",
        b"/* note */ # Heading",
        b"/* note */ ![diagram's preview](image.png)",
        b"/* note */ inside JavaScript's docs.",
        b"/* note */ instanceofHelper explains JavaScript's operator.",
        b"/* note */ extendsHelper describes JavaScript's class.",
        b"/* note */ ```mermaid",
        b"/* note */ ```\n```",
        b"/* note */ in\xc3\xa9",
        b"/* note */ ...spread",
        b"in JavaScript's terminology, a diagram is a graph.",
        b"/* note */ in JavaScript's terminology, a diagram is a graph.",
        b"/* note */ in the docs",
        b"/* note */ instanceof JavaScript's class hierarchy.",
        b"/* note */ extends JavaScript's base class.",
        b"- JavaScript's list item.",
        b"(JavaScript's note)",
        b"[JavaScript's link](https://example.com)",
        b"/* note */ + 'unclosed",
        b"/* note */ <Widget />",
        b"/* note */ <details>It's broken</details>",
    ] {
        assert!(
            matches!(leading_esm_continuation(prose), LeadingContinuation::End),
            "{prose:?}"
        );
    }

    for continuation in [
        b"/* compare */ != String.raw`".as_slice(),
        b"/* compare */ !== String.raw`",
        b"/* membership */ in { a: 1 }",
        b"/* membership */ in { [String.raw`",
        b"/* membership */ in {",
        b"/* membership */ in /* unclosed",
        b"/* instance */ instanceof Error",
        b"/* instance */ instanceof (class { x = `",
        b"/* inherit */ extends Base",
        b"/* inherit */ extends Base {}",
        b"/* inherit */ extends (class { x = `",
        b"/* chain */ .render(String.raw`",
        b"/* call */ (String.raw`",
        b"/* index */ [String.raw`",
        b"/* ternary */ ? String.raw`",
        b"/* choice */ ? <Widget /> : String.raw`",
        b"/* choice */ ? <Widget /> : fallback",
        b"/* guard */ && <Widget />",
        b"/* opt */ ?.render(String.raw`",
        b"/* a */ != /* b */ String.raw`",
        b"/* a */ +/* b */ `",
        b"/* concat */ + `template",
        b"/* escaped-quote */ + 'line\\",
        b"/* divide */ / 2",
        b"/* template */ `template",
        b"/* double-backtick */ ``",
    ] {
        assert!(
            matches!(
                leading_esm_continuation(continuation),
                LeadingContinuation::Continue
            ),
            "{continuation:?}"
        );
    }

    for deferred in [
        b"".as_slice(),
        b"   \t  ",
        b"// comment only",
        b"/* comment only */",
        b"/* first */ /* second */ // trailing",
        b"/* unclosed block comment",
        b"/* closed */ /* unclosed block comment",
    ] {
        assert!(
            matches!(
                leading_esm_continuation(deferred),
                LeadingContinuation::Defer
            ),
            "{deferred:?}"
        );
    }
}

#[test]
fn classifies_deferred_indented_blocks_for_comments_and_continuations() {
    let mut unclosed = MdxExpressionScanner::default();
    unclosed.observe_source(b"export const draft = 'no semi'\n");
    assert!(unclosed.is_masking_markdown());
    unclosed.observe_indented_code_while_masking(b"    /* unclosed glob comment\n");
    assert!(!unclosed.is_masking_markdown());

    let mut comment_only = MdxExpressionScanner::default();
    comment_only.observe_source(b"export const formatter = base\n");
    assert!(comment_only.is_masking_markdown());
    comment_only.observe_indented_code_while_masking(b"    /* comment only */\n");
    assert!(comment_only.is_masking_markdown());
    assert!(comment_only.is_esm_line_complete());
    comment_only.observe_indented_code_while_masking(b"    .render(String.raw`\n");
    assert!(comment_only.is_masking_markdown());
    assert!(!comment_only.is_esm_line_complete());
}

#[test]
fn tracks_completed_and_multiline_jsx_operands_in_esm_exports() {
    for lines in [
        b"export const choice = enabled\n/* choice */ ? <Widget /> : <Fallback />\n".as_slice(),
        b"export const guard = enabled\n/* guard */ && <Widget />\n".as_slice(),
    ] {
        let mut scanner = MdxExpressionScanner::default();
        scanner.observe_source(lines);
        assert!(scanner.is_esm_line_complete(), "{lines:?}");
        scanner.resolve_deferred_esm_before_markdown("```mermaid", 0);
        assert!(!scanner.is_masking_markdown(), "{lines:?}");
    }

    let mut multiline = MdxExpressionScanner::default();
    multiline.observe_source(b"export const card = <Card prop={1}>\n  <Icon />\n");
    assert!(multiline.is_masking_markdown());
    assert!(!multiline.is_esm_line_complete());
    multiline.observe_source(b"</Card>\n");
    assert!(multiline.is_esm_line_complete());
    multiline.resolve_deferred_esm_before_markdown("```mermaid", 0);
    assert!(!multiline.is_masking_markdown());
}
