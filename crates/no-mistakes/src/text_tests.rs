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
