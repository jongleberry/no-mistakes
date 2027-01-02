use crate::text::{escape_control_chars, source_excerpt};

#[test]
fn short_single_line_expressions_are_preserved_verbatim() {
    assert_eq!(source_excerpt("row.label"), "row.label");
    assert_eq!(
        source_excerpt(r#"{ "data-testid": "save" }"#),
        r#"{ "data-testid": "save" }"#
    );
    assert_eq!(source_excerpt("café 日本語 🚀"), "café 日本語 🚀");
}

#[test]
fn multiline_and_control_characters_are_normalized_to_one_line() {
    let raw = "  \nitems.map((item) =>\t<span>\n  {item.label}\n</span>)\r\n  ";
    assert_eq!(
        source_excerpt(raw),
        "items.map((item) => <span> {item.label} </span>)"
    );
    assert_eq!(source_excerpt("label\u{202e}end"), r"label\u{202e}end");
    assert_eq!(
        escape_control_chars("plain\u{202e}text"),
        r"plain\u{202e}text"
    );
}

#[test]
fn long_expressions_are_truncated_with_ellipsis_and_hash() {
    let raw = "buildWorkspaceControlAttributes(workspaceConfig, primarySection, secondaryFallbackOptions)";
    let excerpt = source_excerpt(raw);
    assert!(excerpt.chars().count() <= 80, "{excerpt}");
    assert!(!excerpt.contains(['\n', '\r', '\t']), "{excerpt}");
    assert!(excerpt.contains('…'), "{excerpt}");
    assert!(excerpt.contains(" [#"), "{excerpt}");
    assert!(excerpt.ends_with(']'), "{excerpt}");
    assert_eq!(excerpt, source_excerpt(raw));
}

#[test]
fn long_unicode_expressions_slice_on_character_boundaries() {
    let raw = r#"formatLocalizedLabel("workspace summary café日本語🚀 résumé preview with fallback 日本語🚀 label")"#;
    let excerpt = source_excerpt(raw);
    assert!(excerpt.chars().count() <= 80, "{excerpt}");
    assert!(excerpt.contains('…'), "{excerpt}");
    assert!(excerpt.contains("café…"), "{excerpt}");
    assert!(excerpt.contains("日本語🚀 label\")"), "{excerpt}");
}

#[test]
fn distinct_long_expressions_sharing_prefix_and_suffix_stay_distinguishable() {
    let first =
        "buildSharedNavigationCaption(workspaceNavigationSectionAlpha, defaultFallbackLabelValue)";
    let second =
        "buildSharedNavigationCaption(workspaceNavigationSectionBeta, defaultFallbackLabelValue)";
    assert_eq!(&first[..55], &second[..55]);
    assert_eq!(&first[first.len() - 28..], &second[second.len() - 28..]);
    let first_excerpt = source_excerpt(first);
    let second_excerpt = source_excerpt(second);
    assert_ne!(first_excerpt, second_excerpt);
    assert!(first_excerpt.contains(" [#"));
    assert!(second_excerpt.contains(" [#"));
}
