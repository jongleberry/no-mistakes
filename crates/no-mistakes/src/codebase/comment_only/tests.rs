use super::*;

#[test]
fn test_empty_string() {
    assert_eq!(classify_content("", "ts"), ContentKind::Empty);
}

#[test]
fn test_whitespace_only() {
    assert_eq!(classify_content("   \n\t\n  ", "js"), ContentKind::Empty);
}

#[test]
fn test_ts_line_comment_only() {
    let src = "// this is a comment\n// another comment\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::CommentsOnly);
}

#[test]
fn test_ts_block_comment_only() {
    let src = "/* block\n   comment\n*/\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::CommentsOnly);
}

#[test]
fn test_ts_has_content() {
    let src = "// comment\nconst x = 1;\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::HasContent);
}

#[test]
fn test_tsx_has_content() {
    let src = "export default function App() { return <div />; }\n";
    assert_eq!(classify_content(src, "tsx"), ContentKind::HasContent);
}

#[test]
fn test_mjs_comments_only() {
    let src = "// @ts-nocheck\n/* nothing here */\n";
    assert_eq!(classify_content(src, "mjs"), ContentKind::CommentsOnly);
}

#[test]
fn test_inline_block_comment_then_code() {
    let src = "/* comment */ const x = 1;\n";
    assert_eq!(classify_content(src, "js"), ContentKind::HasContent);
}

#[test]
fn test_sql_line_comment_only() {
    let src = "-- drop table\n-- dangerous\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::CommentsOnly);
}

#[test]
fn test_sql_has_content() {
    let src = "-- comment\nSELECT 1;\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::HasContent);
}

#[test]
fn test_rs_comments_only() {
    let src = "// comment\n/* placeholder */\n";
    assert_eq!(classify_content(src, "rs"), ContentKind::CommentsOnly);
}

#[test]
fn test_css_has_content() {
    let src = "/* reset */\nbody { margin: 0; }\n";
    assert_eq!(classify_content(src, "css"), ContentKind::HasContent);
}

#[test]
fn test_md_html_comment_only() {
    let src = "<!-- comment -->\n";
    assert_eq!(classify_content(src, "md"), ContentKind::CommentsOnly);
}

#[test]
fn test_md_multiline_comment_only() {
    let src = "<!--\n  multi-line\n  comment\n-->\n";
    assert_eq!(classify_content(src, "md"), ContentKind::CommentsOnly);
}

#[test]
fn test_md_has_content() {
    let src = "<!-- comment -->\n# Heading\n";
    assert_eq!(classify_content(src, "md"), ContentKind::HasContent);
}

#[test]
fn test_unknown_ext_always_has_content() {
    let src = "// this looks like a comment but extension is unknown\n";
    assert_eq!(classify_content(src, "xyz"), ContentKind::HasContent);
}

#[test]
fn test_unknown_ext_whitespace_is_empty() {
    assert_eq!(classify_content("   \n", "xyz"), ContentKind::Empty);
}

#[test]
fn test_c_style_blank_line_between_comments() {
    let src = "// first\n\n// second\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::CommentsOnly);
}

#[test]
fn test_c_style_code_after_block_close() {
    let src = "/* start\n*/ const x = 1;\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::HasContent);
}

#[test]
fn test_sql_blank_line_between_dash_comments() {
    let src = "-- first\n\n-- second\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::CommentsOnly);
}

#[test]
fn test_sql_multiline_block_comment_only() {
    let src = "/*\n still in block\n*/\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::CommentsOnly);
}

#[test]
fn test_sql_code_after_multiline_block_close() {
    let src = "/* comment\n*/ SELECT 1;\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::HasContent);
}

#[test]
fn test_sql_inline_block_comment_with_code() {
    let src = "/* comment */ SELECT 1;\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::HasContent);
}

#[test]
fn test_md_blank_line_in_comment_context() {
    let src = "<!-- first -->\n\n<!-- second -->\n";
    assert_eq!(classify_content(src, "md"), ContentKind::CommentsOnly);
}

#[test]
fn test_md_content_after_close_in_multiline_comment() {
    let src = "<!--\n still commenting --> real text\n";
    assert_eq!(classify_content(src, "md"), ContentKind::HasContent);
}

#[test]
fn test_md_content_on_same_line_after_comment_close() {
    let src = "<!-- comment --> some text\n";
    assert_eq!(classify_content(src, "md"), ContentKind::HasContent);
}

#[test]
fn test_c_style_chained_block_comments_only() {
    let src = "/* a */ /* b */\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::CommentsOnly);
}

#[test]
fn test_c_style_chained_block_then_code() {
    let src = "/* a */ /* b */ const x = 1;\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::HasContent);
}

#[test]
fn test_c_style_chained_block_after_multiline_close() {
    let src = "/*\n still in block */ /* another block */\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::CommentsOnly);
}

#[test]
fn test_c_style_tail_unclosed_block() {
    let src = "/* a */ /* unclosed\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::CommentsOnly);
}

#[test]
fn test_c_style_tail_line_comment_after_block() {
    let src = "/* a */ // line comment\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::CommentsOnly);
}

#[test]
fn test_sql_chained_block_comments_only() {
    let src = "/* a */ /* b */\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::CommentsOnly);
}

#[test]
fn test_sql_chained_block_then_code() {
    let src = "/* a */ /* b */ SELECT 1;\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::HasContent);
}

#[test]
fn test_sql_tail_dash_comment_after_block() {
    let src = "/* a */ -- comment\n";
    assert_eq!(classify_content(src, "sql"), ContentKind::CommentsOnly);
}

#[test]
fn test_md_chained_html_comments_only() {
    let src = "<!-- a --> <!-- b -->\n";
    assert_eq!(classify_content(src, "md"), ContentKind::CommentsOnly);
}

#[test]
fn test_md_chained_html_then_content() {
    let src = "<!-- a --> <!-- b --> real text\n";
    assert_eq!(classify_content(src, "md"), ContentKind::HasContent);
}

#[test]
fn test_md_tail_unclosed_comment() {
    let src = "<!-- a --> <!-- unclosed\n";
    assert_eq!(classify_content(src, "md"), ContentKind::CommentsOnly);
}

#[test]
fn test_js_shebang_and_comment_only() {
    let src = "#!/usr/bin/env node\n// comment\n";
    assert_eq!(classify_content(src, "js"), ContentKind::CommentsOnly);
}

#[test]
fn test_ts_shebang_and_comment_only() {
    let src = "#!/usr/bin/env tsx\n/* comment */\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::CommentsOnly);
}

#[test]
fn test_js_shebang_only_no_newline() {
    let src = "#!/usr/bin/env node";
    assert_eq!(classify_content(src, "js"), ContentKind::CommentsOnly);
}

#[test]
fn test_js_bom_shebang_and_comment_only() {
    let src = "\u{feff}#!/usr/bin/env node\n// comment\n";
    assert_eq!(classify_content(src, "mjs"), ContentKind::CommentsOnly);
}

#[test]
fn test_js_shebang_with_code() {
    let src = "#!/usr/bin/env node\nconsole.log('ok');\n";
    assert_eq!(classify_content(src, "js"), ContentKind::HasContent);
}

#[test]
fn test_ts_shebang_with_code() {
    let src = "#!/usr/bin/env tsx\nexport const ok = true;\n";
    assert_eq!(classify_content(src, "ts"), ContentKind::HasContent);
}

#[test]
fn test_js_shebang_after_comment_is_not_stripped() {
    let src = "// comment\n#!/usr/bin/env node\n";
    assert_eq!(classify_content(src, "js"), ContentKind::HasContent);
}

#[test]
fn javascript_line_terminators_end_comments_and_shebangs() {
    for end in ['\r', '\n', '\u{2028}', '\u{2029}'] {
        for header in ["// heading", "#!/usr/bin/env node"] {
            let code = format!("{header}{end}export const active = true;");
            let comments = format!("{header}{end}// placeholder");
            assert_eq!(classify_content(&code, "js"), ContentKind::HasContent);
            assert_eq!(classify_content(&comments, "js"), ContentKind::CommentsOnly);
        }
    }
    let rust = "// heading\u{2028}still a comment";
    assert_eq!(classify_content(rust, "rs"), ContentKind::CommentsOnly);
}

#[test]
fn test_rs_inner_attribute_is_content() {
    let src = "#![allow(dead_code)]\n// comment\n";
    assert_eq!(classify_content(src, "rs"), ContentKind::HasContent);
}
