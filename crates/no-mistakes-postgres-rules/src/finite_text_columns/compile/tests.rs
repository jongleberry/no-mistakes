use super::super::Options;
use super::{compile, may_match_type};

#[test]
fn unresolved_type_matching_requires_compatible_names_and_schemas() {
    for (authored, configured, expected) in [
        ("public._account_state", "public.account_state[]", true),
        ("public.account_state[]", "public._account_state", true),
        ("public._account_state", "audit.account_state[]", false),
        ("public._account_state", "public.job_state[]", false),
        ("account_state", "public.account_state", true),
    ] {
        assert_eq!(
            may_match_type(authored, configured, None),
            expected,
            "{authored} vs {configured}"
        );
    }
}

#[test]
fn shadowed_array_aliases_require_a_possible_owner() {
    let possible = ["audit".into(), "public".into()];
    for (authored, configured, expected) in [
        ("_delivery_state", "audit.delivery_state[]", true),
        ("delivery_state[]", "public._delivery_state", true),
        ("_delivery_state", "archive.delivery_state[]", false),
        ("_delivery_state", "public.delivery_state[]", false),
        ("_delivery_state", "public._delivery_state", true),
        ("_delivery_state", "delivery_state[]", true),
        ("delivery_state", "audit.delivery_state", true),
    ] {
        assert_eq!(
            may_match_type(authored, configured, Some(&possible)),
            expected,
            "{authored} vs {configured}"
        );
    }
}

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
            "schemaCatalogPath: schema.json\ncolumnTypes: []\n",
            "columnTypes: empty",
        ),
        (
            "schemaCatalogPath: schema.json\nnamePatterns: ['[']\n",
            "option namePatterns: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\nignoreTablePatterns: ['[']\n",
            "option ignoreTablePatterns: invalid regex",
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
            "schemaCatalogPath: schema.json\nallow:\n  - object: table:orders\n    reason: because\n",
            "option allow: expected a column object ref, got table:orders",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: 'column:a.b'\n    reason: one\n  - object: 'column:a.b'\n    reason: two\n",
            "option allow: duplicate entry column:a.b",
        ),
    ] {
        expect_err(yaml, snippet);
    }
}
