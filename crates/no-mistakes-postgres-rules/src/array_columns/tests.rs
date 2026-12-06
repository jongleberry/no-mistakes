use super::compile::compile;
use super::scan::element_type;
use super::Options;

fn expect_err(yaml: &str, snippet: &str) {
    let options: Options = serde_yaml::from_str(yaml).unwrap();
    let error = match compile(&options, None) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected config error containing {snippet}"),
    };
    assert!(error.contains(snippet), "{error}");
}

#[test]
fn every_option_error_is_reported() {
    for (yaml, snippet) in [
        ("schemaCatalogPath: ''\n", "schemaCatalogPath: required"),
        ("schemaCatalogPath: '   '\n", "schemaCatalogPath: required"),
        (
            "schemaCatalogPath: schema.json\nallowElementTypes: [UUID]\n",
            "option allowElementTypes: overlaps neverAllowElementTypes: UUID",
        ),
        (
            "schemaCatalogPath: schema.json\nneverAllowElementTypes: [text]\nallowElementTypes: [TEXT, int]\n",
            "option allowElementTypes: overlaps neverAllowElementTypes: TEXT",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: 'column:a.b'\n    reason: ' '\n",
            "option allow: entry column:a.b needs a reason",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: nope\n    reason: because\n",
            "option allow: invalid object ref nope",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: 'table:records'\n    reason: because\n",
            "option allow: invalid object ref table:records",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: 'column:a.b'\n    reason: one\n  - object: 'column:a.b'\n    reason: two\n",
            "option allow: duplicate entry column:a.b",
        ),
    ] {
        expect_err(yaml, snippet);
    }
}

#[test]
fn element_type_strips_trailing_array_dimensions_only() {
    assert_eq!(element_type("text"), None);
    assert_eq!(element_type("text[]"), Some("text"));
    assert_eq!(element_type("integer[][]"), Some("integer"));
    assert_eq!(
        element_type("character varying[]"),
        Some("character varying")
    );
    assert_eq!(element_type("Uuid[]"), Some("Uuid"));
}
