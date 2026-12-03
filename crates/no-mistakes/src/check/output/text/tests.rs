use super::{escaped, site_location};
use no_mistakes::check_ratchet::BaselineSite;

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

#[test]
fn diagnostic_site_without_a_line_displays_the_file_path() {
    let site = BaselineSite {
        kind: "unanalyzable".into(),
        file: "queries.sql".into(),
        fingerprint: String::new(),
        analysis_profiles: Default::default(),
        line: None,
        exemption: None,
        message: None,
    };
    assert_eq!(site_location(&site), "queries.sql");
}
