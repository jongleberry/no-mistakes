use super::extract_format_captures;

#[test]
fn decodes_escapes_continuations_raw_and_crlf() {
    assert_eq!(
        extract_format_captures(r#""\x7bLIMIT} \u{00_7b}UNI\u{7d}""#, 10),
        vec![("LIMIT".to_string(), 10), ("UNI".to_string(), 10)]
    );
    assert_eq!(
        extract_format_captures("\"\\\r\n  \n  \\x7bNEXT}\"", 5),
        vec![("NEXT".to_string(), 7)]
    );
    assert_eq!(
        extract_format_captures("r#\"a\r\n{RAW_ONE}\"#", 20),
        vec![("RAW_ONE".to_string(), 21)]
    );
    assert_eq!(
        extract_format_captures(r#""\n\r\t\\\0\'\" {AFTER_SIMPLE}""#, 3),
        vec![("AFTER_SIMPLE".to_string(), 3)]
    );
    assert!(extract_format_captures(r#""\x7b\x7bNOT_CAPTURED}} \u{cafe}""#, 1).is_empty());
    assert!(extract_format_captures("r", 1).is_empty());
    assert!(extract_format_captures("x", 1).is_empty());
    assert!(extract_format_captures("\"\\\"", 1).is_empty());
    assert!(extract_format_captures("\"\\z\"", 1).is_empty());
}
