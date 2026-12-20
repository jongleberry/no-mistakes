use super::{fingerprint_call as ts_fingerprint, line_comments};
use crate::codebase::postgres::ratchet::non_ts::{exemptions, fingerprint_call, NonTsLanguage};
use std::path::Path;

#[test]
fn csharp_and_swift_fingerprints_and_exemptions_use_tree_sitter() {
    assert!(matches!(
        NonTsLanguage::from_path(Path::new("a.rs")),
        NonTsLanguage::Rust
    ));
    assert!(matches!(
        NonTsLanguage::from_path(Path::new("a.py")),
        NonTsLanguage::Python
    ));
    assert!(matches!(
        NonTsLanguage::from_path(Path::new("a.cs")),
        NonTsLanguage::CSharp
    ));
    assert!(matches!(
        NonTsLanguage::from_path(Path::new("a.swift")),
        NonTsLanguage::Swift
    ));
    assert_eq!(
        ts_fingerprint(
            "cmd.ExecuteReader(/* c */)",
            tree_sitter_c_sharp::LANGUAGE.into()
        ),
        fingerprint_call("cmd.ExecuteReader()", 0, NonTsLanguage::CSharp, None),
    );
    assert_eq!(
        ts_fingerprint(
            "conn.query(sql /* c */)",
            tree_sitter_swift::LANGUAGE.into()
        ),
        fingerprint_call("conn.query(sql)", 0, NonTsLanguage::Swift, None),
    );
    assert_eq!(
        line_comments(
            "// note\ncmd.ExecuteReader();",
            tree_sitter_c_sharp::LANGUAGE.into()
        )
        .len(),
        1
    );
    let cs_reasons = exemptions(
        "// no-mistakes-unanalyzable: dynamic-cs\ncmd.ExecuteReader();\n",
        NonTsLanguage::CSharp,
    );
    assert_eq!(cs_reasons.get(&2).map(String::as_str), Some("dynamic-cs"));
    let sw_reasons = exemptions(
        "// no-mistakes-unanalyzable: dynamic-swift\nconn.query(sql)\n",
        NonTsLanguage::Swift,
    );
    assert_eq!(
        sw_reasons.get(&2).map(String::as_str),
        Some("dynamic-swift")
    );
}
