use super::escaped;

#[test]
fn diagnostic_text_retains_unicode_paths_and_escapes_record_separators() {
    assert_eq!(escaped("src/café.sql:2"), "src/café.sql:2");
    assert_eq!(
        escaped("src/line\nbreak\r\t\x1b\u{2028}\u{2029}.sql"),
        r"src/line\nbreak\r\t\u{1b}\u{2028}\u{2029}.sql"
    );
    assert_eq!(escaped("::error.sql:1"), r"\u{3a}:error.sql:1");
    assert_eq!(escaped("  ::error.sql:1"), r"  \u{3a}:error.sql:1");
}
