use super::{escaped, site_location, usable_path};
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
    assert_eq!(
        escaped("##vso[task.logissue type=error]boom"),
        r"\u{23}#vso[task.logissue type=error]boom"
    );
}

#[test]
fn diagnostic_site_without_a_line_displays_the_file_path() {
    let site = BaselineSite {
        complexity_symbol: None,
        diagnostic_file: None,
        kind: "unanalyzable".into(),
        file: "queries.sql".into(),
        fingerprint: String::new(),
        legacy_fingerprints: Vec::new(),
        analysis_profiles: Default::default(),
        line: None,
        exemption: None,
        message: None,
    };
    assert_eq!(site_location(&site), "queries.sql");
}

#[test]
fn paths_mode_preserves_the_original_file_name() {
    for file in ["::error.sql", "  ::notice.sql"] {
        let output = usable_path(file);
        assert_eq!(output, format!("./{file}"));
        assert_eq!(
            std::path::Path::new(output.as_ref())
                .strip_prefix(".")
                .unwrap(),
            std::path::Path::new(file),
        );
    }
    assert_eq!(usable_path("src/café.sql"), "src/café.sql");
}
