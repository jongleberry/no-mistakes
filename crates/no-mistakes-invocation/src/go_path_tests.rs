use super::{decode_go_path, is_local_replace_path};

#[test]
fn decodes_unquoted_raw_and_quoted_go_paths() {
    assert_eq!(decode_go_path("./sdk").as_deref(), Some("./sdk"));
    assert_eq!(
        decode_go_path("`./raw//sdk`").as_deref(),
        Some("./raw//sdk")
    );
    assert_eq!(
        decode_go_path(r#""./dir with spaces""#).as_deref(),
        Some("./dir with spaces")
    );
    assert_eq!(
        decode_go_path(r#""\a\b\f\n\r\t\v\\\"""#).as_deref(),
        Some("\x07\x08\x0c\n\r\t\x0b\\\"")
    );
    assert_eq!(decode_go_path(r#""\x2e/sdk""#).as_deref(), Some("./sdk"));
    assert_eq!(decode_go_path(r#""\056/sdk""#).as_deref(), Some("./sdk"));
    assert_eq!(decode_go_path(r#""\u002e/sdk""#).as_deref(), Some("./sdk"));
    assert_eq!(
        decode_go_path(r#""\U0000002e/sdk""#).as_deref(),
        Some("./sdk")
    );
}

#[test]
fn rejects_invalid_or_non_utf8_quoted_literals() {
    for bad in [
        r#""unterminated"#,
        "\"a\nb\"",
        "\"a\"b\"",
        r#""\q""#,
        r#""\400""#,
        r#""\xff/sdk""#,
        r#""\ud800""#,
        r#""\x2""#,
    ] {
        assert_eq!(decode_go_path(bad), None, "{bad:?}");
    }
}

#[test]
fn classifies_local_and_remote_replace_paths() {
    for local in [
        ".",
        "..",
        "./sdk",
        "../shared",
        r".\sdk",
        r"..\shared",
        "/opt/mod",
    ] {
        assert!(is_local_replace_path(local), "{local:?}");
    }
    for remote in ["example.com/mod", "sdk", ""] {
        assert!(!is_local_replace_path(remote), "{remote:?}");
    }
}
