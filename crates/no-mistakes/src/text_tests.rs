use super::escape_control_chars;

#[test]
fn escapes_control_characters_and_unicode_line_separators_only() {
    assert_eq!(
        escape_control_chars("plain-rule_id-123"),
        "plain-rule_id-123"
    );
    assert_eq!(
        escape_control_chars("rule\u{1b}\n\u{85}\u{2028}\u{2029}"),
        r"rule\u{1b}\n\u{85}\u{2028}\u{2029}"
    );
}

#[test]
fn test_no_duplicate_bodies_borrows_crlf_and_lf_sources() {
    let root = crate::test_support::rule_fixture_root("test-no-duplicate-bodies")
        .with_file_name("review")
        .join("include-scope/spec");
    for name in ["lf.test.js", "crlf.test.js"] {
        let source = std::fs::read_to_string(root.join(name)).unwrap();
        assert_eq!(source.contains("\r\n"), name == "crlf.test.js");
        assert!(
            matches!(
                super::normalize_js_line_breaks(&source),
                std::borrow::Cow::Borrowed(_)
            ),
            "{name}"
        );
    }
}
