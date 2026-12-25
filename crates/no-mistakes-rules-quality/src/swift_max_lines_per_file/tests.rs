use super::*;

#[test]
fn empty_whitespace_and_bom_only_sources_count_zero() {
    assert_eq!(count_code_lines(""), Ok(0));
    assert_eq!(count_code_lines("\u{FEFF}"), Ok(0));
    assert_eq!(count_code_lines("   \n\t\r\n  "), Ok(0));
    assert_eq!(count_code_lines("\u{FEFF}\n  // header\n"), Ok(0));
}

#[test]
fn line_and_doc_comments_are_ignored() {
    let source = "\
// file header
/// Doc summary
/// - Parameter value: input
let value = 1 // trailing comment
let next = 2
";
    assert_eq!(count_code_lines(source), Ok(2));
}

#[test]
fn block_doc_and_nested_block_comments_are_ignored() {
    let source = "\
/* single-line block */
/**
 * doc block
 */
/* outer
   /* nested /* deeply nested */ still nested */
   back to outer
*/
/* first */   /* second */
let item = 1
";
    assert_eq!(count_code_lines(source), Ok(1));
}

#[test]
fn mixed_code_and_comments_count_once_per_line() {
    let source = "\
/* lead */ let first = 1 /* mid */ + 2
let second = /* open
  comment body
*/ 3
let third = 4 /* open
  still comment */
";
    assert_eq!(count_code_lines(source), Ok(4));
}

#[test]
fn strings_and_extended_raw_strings_keep_comment_markers_as_code() {
    let source = r##"
let line = "http://example.invalid // not a comment"
let block = "/* not a comment */"
let raw = #"keep // and /* inside raw */"#
"##;
    assert_eq!(count_code_lines(source), Ok(3));
}

#[test]
fn multiline_string_counts_non_blank_lines_and_skips_blanks() {
    let source = r###"
let template = """
    // not a comment
    /* also not a comment */

    final line
    """
let rawTemplate = #"""
    // raw multiline line
    """#
"###;
    assert_eq!(count_code_lines(source), Ok(8));
}

#[test]
fn comments_inside_string_interpolation_are_stripped() {
    let source = r#"
let message = "value: \(
    /* comment only inside interpolation */
    total
)"
"#;
    assert_eq!(count_code_lines(source), Ok(3));
}

#[test]
fn extended_regex_literal_with_comment_markers_counts_as_code() {
    let source = "\
let pattern = #/a // b/#
let other = /a + b/
";
    assert_eq!(count_code_lines(source), Ok(2));
}

#[test]
fn valid_slash_star_and_custom_operators_are_counted() {
    let source = "\
infix operator <*>
let result = left / right * factor
let combined = left <*> right
";
    assert_eq!(count_code_lines(source), Ok(3));
}

#[test]
fn crlf_and_missing_trailing_newline_are_counted() {
    assert_eq!(count_code_lines("let a = 1\r\n// note\r\nlet b = 2"), Ok(2));
}

#[test]
fn syntax_errors_report_unanalyzable_finding() {
    for broken in [
        "/* unclosed block",
        "/* outer /* inner */",
        "/* outer /* inner */\nlet x = 1\n",
        "let a = 1 */ 2\n",
        "let text = \"\"\"\nunclosed",
        "func broken( {",
    ] {
        assert_eq!(count_code_lines(broken), Err(SwiftSyntaxError), "{broken}");
        let finding = evaluate(
            Path::new("/repo"),
            Path::new("/repo/Broken.swift"),
            broken,
            10,
        )
        .expect("syntax error must emit finding");
        assert_eq!(finding.rule, RULE_ID);
        assert_eq!(finding.file, "Broken.swift");
        assert_eq!(finding.line, 1);
        assert_eq!(finding.target.as_deref(), Some("unanalyzable"));
        assert!(
            finding.message.contains("could not parse this Swift file"),
            "{}",
            finding.message
        );
    }
}

#[test]
fn evaluate_checks_boundary_limits() {
    let source = "let a = 1\n// comment\nlet b = 2\n";
    assert!(evaluate(Path::new("/repo"), Path::new("/repo/Ok.swift"), source, 2).is_none());
    let finding = evaluate(Path::new("/repo"), Path::new("/repo/Over.swift"), source, 1)
        .expect("over limit must report");
    assert_eq!(finding.rule, RULE_ID);
    assert_eq!(finding.file, "Over.swift");
    assert_eq!(finding.line, 1);
    assert!(finding.target.is_none());
    assert_eq!(
        finding.message,
        "2 code lines (max 1) - split into smaller types or files"
    );
    assert!(evaluate(Path::new("/repo"), Path::new("/repo/Empty.swift"), "", 0).is_none());
}
