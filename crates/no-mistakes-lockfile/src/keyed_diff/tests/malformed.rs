use super::{diff, fixture, KeyFormat, KeyOptions};

#[test]
fn keyed_json_rejects_invalid_array_entries_and_shape() {
    let options = KeyOptions {
        format: KeyFormat::Json,
        array: Some("fixtures".to_string()),
        id_field: Some("id".to_string()),
    };
    let invalid_id = "JSON array entry needs a nonempty string \"id\"";
    assert_rejected_fixtures(
        &options,
        "json-array",
        "json",
        &[
            ("missing-id", invalid_id),
            ("nonstring-id", invalid_id),
            ("empty-id", invalid_id),
            ("malformed", "duplicate key \"duplicate\""),
            ("invalid-syntax", "invalid JSON"),
            ("not-an-array", "expected a JSON array at \"fixtures\""),
        ],
    );
}

#[test]
fn keyed_diff_rejects_invalid_options_without_a_file() {
    let input = fixture("json-array", "invalid-options", "json");
    let options: Vec<KeyOptions> = serde_json::from_slice(&input).unwrap();
    assert_eq!(options.len(), 4);
    for options in options {
        assert!(diff(&options, None, None).is_err(), "{options:?}");
    }
}

#[test]
fn keyed_strings_decodes_equivalent_escape_forms() {
    let options = KeyOptions {
        format: KeyFormat::Strings,
        array: None,
        id_field: None,
    };
    let escaped = fixture("strings", "escaped-controls", "strings");
    let unicode = fixture("strings", "unicode-controls", "strings");
    assert_eq!(
        diff(&options, None, Some(&escaped)).unwrap().added,
        ["help"]
    );
    assert!(diff(&options, Some(&escaped), Some(&unicode))
        .unwrap()
        .is_empty());
}

#[test]
fn keyed_strings_rejects_unterminated_entries_and_invalid_escapes() {
    let options = KeyOptions {
        format: KeyFormat::Strings,
        array: None,
        id_field: None,
    };
    assert_rejected_fixtures(
        &options,
        "strings",
        "strings",
        &[
            ("unclosed-comment", "unclosed strings comment"),
            ("missing-semicolon", "expected ';' in strings entry"),
            ("unquoted-key", "expected '\"' in strings entry"),
            ("missing-equals", "expected '=' in strings entry"),
            ("duplicate-key", "duplicate key \"alpha\""),
            ("unclosed-inline-comment", "unclosed strings comment"),
            ("incomplete-escape", "incomplete strings escape"),
            ("invalid-hex-escape", "invalid strings Unicode escape"),
            ("non-ascii-octal", "non-ASCII strings octal escape"),
        ],
    );
}

#[test]
fn keyed_strings_rejects_incomplete_utf8_sequences() {
    let options = KeyOptions {
        format: KeyFormat::Strings,
        array: None,
        id_field: None,
    };
    let source = fixture("strings", "moved", "strings");
    let emoji = std::str::from_utf8(&source).unwrap().find('🚀').unwrap();
    assert_eq!(
        diff(&options, None, Some(&source)).unwrap().added,
        ["alpha", "moving", "removed"]
    );
    let error = diff(&options, None, Some(&source[..emoji + 1])).unwrap_err();
    assert!(format!("{error:#}").starts_with("could not parse head content: expected UTF-8 text"));
}

#[test]
fn keyed_resx_rejects_malformed_xml_and_ambiguous_data() {
    let options = KeyOptions {
        format: KeyFormat::Resx,
        array: None,
        id_field: None,
    };
    assert_rejected_fixtures(
        &options,
        "resx",
        "resx",
        &[
            ("malformed", "invalid resx XML"),
            ("wrong-root", "expected a resx root element"),
            ("missing-name", "resx data needs a name attribute"),
            ("missing-value", "resx data needs a value element"),
            ("duplicate-value", "resx data has multiple value elements"),
            ("duplicate-data", "duplicate key \"alpha\""),
            ("nested-value", "resx values must contain text"),
        ],
    );
}

#[test]
fn keyed_xcstrings_validates_schema_duplicates_and_source_language() {
    let options = KeyOptions {
        format: KeyFormat::Xcstrings,
        array: None,
        id_field: None,
    };
    assert_rejected_fixtures(
        &options,
        "xcstrings",
        "xcstrings",
        &[
            ("malformed", "duplicate key \"alpha\""),
            ("invalid-json", "invalid xcstrings JSON"),
            ("not-an-object", "expected an xcstrings JSON object"),
            ("unsupported-version", "unsupported xcstrings version"),
            (
                "missing-source-language",
                "xcstrings requires a nonempty sourceLanguage",
            ),
            ("missing-strings", "xcstrings requires a strings object"),
            (
                "invalid-entry",
                "xcstrings entry \"alpha\" must be an object",
            ),
        ],
    );
    let base = fixture("xcstrings", "base", "xcstrings");
    let head = fixture("xcstrings", "source-language-head", "xcstrings");
    assert_eq!(
        diff(&options, Some(&base), Some(&head)).unwrap().changed,
        ["alpha", "moving", "removed"]
    );
}

#[test]
fn keyed_stringsdict_validates_plist_structure_and_value_tags() {
    let options = KeyOptions {
        format: KeyFormat::Stringsdict,
        array: None,
        id_field: None,
    };
    assert_rejected_fixtures(
        &options,
        "stringsdict",
        "stringsdict",
        &[
            ("malformed", "invalid stringsdict XML"),
            ("wrong-root", "expected a plist root element"),
            (
                "unsupported-version",
                "unsupported stringsdict plist version",
            ),
            (
                "multiple-roots",
                "expected a single top-level dict in stringsdict",
            ),
            ("odd-dict", "stringsdict dict has unmatched key"),
            ("non-key", "expected key element in stringsdict dict"),
            ("duplicate-key", "duplicate key \"alpha\""),
            (
                "non-dict-entry",
                "stringsdict entry \"alpha\" must be a dict",
            ),
            (
                "unsupported-tag",
                "unsupported stringsdict plist element \"custom\"",
            ),
            ("non-empty-bool", "stringsdict \"true\" must be empty"),
        ],
    );
    let types = fixture("stringsdict", "types", "stringsdict");
    assert_eq!(
        diff(&options, None, Some(&types)).unwrap().added,
        ["sample"]
    );
    let base = fixture("stringsdict", "base", "stringsdict");
    let head = fixture("stringsdict", "head", "stringsdict");
    let doctype = fixture("stringsdict", "doctype", "stringsdict");
    assert_eq!(
        diff(&options, None, Some(&doctype)).unwrap().added,
        ["alpha", "moving", "removed"]
    );
    assert!(diff(&options, Some(&base), Some(&doctype))
        .unwrap()
        .is_empty());
    let changes = diff(&options, Some(&doctype), Some(&head)).unwrap();
    assert_eq!(changes.changed, ["alpha"]);
    assert_eq!(changes.added, ["added"]);
    assert_eq!(changes.removed, ["removed"]);
}

pub(super) fn assert_rejected_fixtures(
    options: &KeyOptions,
    scenario: &str,
    extension: &str,
    cases: &[(&str, &str)],
) {
    let good = fixture(scenario, "base", extension);
    for (name, expected) in cases {
        let malformed = fixture(scenario, name, extension);
        for (base, head, side) in [(&good, &malformed, "head"), (&malformed, &good, "base")] {
            let error = diff(options, Some(base), Some(head)).unwrap_err();
            let diagnostic = format!("{error:#}");
            assert!(
                diagnostic.starts_with(&format!("could not parse {side} content: {expected}")),
                "{scenario}/{name}: {diagnostic}"
            );
        }
    }
}
