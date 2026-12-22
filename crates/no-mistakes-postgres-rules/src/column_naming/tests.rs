// cspell:ignore xuser xdelivery
use super::{compile, Options};
use std::collections::BTreeMap;

fn expect_err(yaml: &str, snippet: &str) {
    let options: Options = serde_yaml::from_str(yaml).unwrap();
    let error = match compile(&options, None) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected a config error containing {snippet}"),
    };
    assert!(error.contains(snippet), "{error}");
}

#[test]
fn unknown_option_keys_are_rejected() {
    let parsed = serde_yaml::from_str::<Options>("schemaCatalogPath: schema.json\ntypeRule: []\n");
    let Err(error) = parsed else {
        panic!("expected unknown field");
    };
    let error = error.to_string();
    assert!(error.contains("unknown field"), "{error}");
}

#[test]
fn unknown_allow_entry_keys_are_rejected() {
    let parsed = serde_yaml::from_str::<Options>(
        "schemaCatalogPath: schema.json\nallow:\n  - object: 'column:a.b'\n    reason: legacy\n    reson: typo\n",
    );
    let Err(error) = parsed else {
        panic!("expected unknown nested field");
    };
    assert!(error.to_string().contains("unknown field"), "{error}");
}

#[test]
fn every_option_error_is_reported() {
    for (yaml, snippet) in [
        ("schemaCatalogPath: ''\n", "schemaCatalogPath: required"),
        ("schemaCatalogPath: '   '\n", "schemaCatalogPath: required"),
        (
            "schemaCatalogPath: schema.json\ntypeRules:\n  - types: []\n    namePattern: _at$\n",
            "typeRules: empty types",
        ),
        (
            "schemaCatalogPath: schema.json\ntypeRules:\n  - types: [boolean]\n    namePattern: '['\n",
            "typeRules: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\ntypeRules:\n  - types: [boolean]\n",
            "typeRules: empty pattern",
        ),
        (
            "schemaCatalogPath: schema.json\ntypeRules:\n  - types: [boolean]\n    namePattern: _at$\n    hint: '   '\n",
            "typeRules: empty hint",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - types: [uuid]\n",
            "nameTypeRules: namePattern is required",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: '   '\n    types: [uuid]\n",
            "nameTypeRules: namePattern is required",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: _at$\n    types: []\n",
            "nameTypeRules: empty types",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: _at$\n",
            "nameTypeRules: empty types",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: price\n    forbiddenTypes: []\n",
            "nameTypeRules: empty forbiddenTypes",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: price\n    forbiddenTypes: [' ']\n",
            "nameTypeRules: empty forbiddenTypes entry",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: price\n    types: [bigint]\n    forbiddenTypes: [numeric]\n",
            "nameTypeRules: set either types or forbiddenTypes, not both",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: price\n    types: []\n    forbiddenTypes: [numeric]\n",
            "nameTypeRules: set either types or forbiddenTypes, not both",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: '['\n    forbiddenTypes: [numeric]\n",
            "nameTypeRules: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: _at$\n    types: [uuid]\n    hint: ''\n",
            "nameTypeRules: empty hint",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: _at$\n    types: [uuid]\n    hint: '  '\n",
            "nameTypeRules: empty hint",
        ),
        (
            "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: '['\n    types: [uuid]\n",
            "nameTypeRules: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\nignoreTablePatterns: ['[']\n",
            "ignoreTablePatterns: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\nignoreTablePatterns: ['  ']\n",
            "ignoreTablePatterns: empty pattern",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetSuffixes:\n    - tables: []\n      suffixes: ['_id']\n",
            "targetSuffixes: empty tables",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetSuffixes:\n    - tables: [users]\n      suffixes: []\n",
            "targetSuffixes: empty suffixes",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetSuffixes:\n    - tables: [users]\n      suffixes: ['']\n",
            "targetSuffixes: empty suffix",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetSuffixes:\n    - tables: [users]\n      suffixes: ['_user_id']\n    - tables: [users]\n      suffixes: ['_by_id']\n",
            "targetSuffixes: table users listed twice",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  reservedSuffixes:\n    - suffix: ''\n      tables: [users]\n",
            "reservedSuffixes: empty suffix",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  reservedSuffixes:\n    - suffix: _id\n      tables: []\n",
            "reservedSuffixes: empty tables",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  reservedSuffixes:\n    - suffix: _id\n      tables: [users]\n    - suffix: _id\n      tables: [teams]\n",
            "reservedSuffixes: duplicate suffix _id",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  reservedSuffixes:\n    - suffix: _id\n      tables: [users]\n      hint: ' '\n",
            "reservedSuffixes: empty hint",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetMatch: sideways\n",
            "targetMatch: unknown value sideways",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetNames:\n    - tablePattern: '['\n      name: item\n",
            "targetNames: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetNames:\n    - tablePattern: ''\n      name: item\n",
            "targetNames: empty pattern",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetNames:\n    - tablePattern: '^a$'\n      name: ''\n",
            "targetNames: empty name",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  targetNames:\n    - tablePattern: '^archived_(.+)_snapshots$'\n      name: '$2'\n",
            "$2 is outside the pattern's groups",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  requireForeignKey:\n    types: []\n    namePattern: _id$\n",
            "requireForeignKey: empty types",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  requireForeignKey:\n    types: [uuid]\n    namePattern: ''\n",
            "requireForeignKey: namePattern is required",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  requireForeignKey:\n    types: [uuid]\n    namePattern: '['\n",
            "requireForeignKey: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  requireForeignKey:\n    types: [uuid]\n    namePattern: _id$\n    exempt:\n      - namePattern: '^cursor_'\n        reason: '   '\n",
            "exempt entry ^cursor_ needs a reason",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  requireForeignKey:\n    types: [uuid]\n    namePattern: _id$\n    exempt:\n      - namePattern: '['\n        reason: because\n",
            "requireForeignKey: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  requireForeignKey:\n    types: [uuid]\n    namePattern: _id$\n    exempt:\n      - namePattern: ''\n        reason: because\n",
            "requireForeignKey: empty pattern",
        ),
        (
            "schemaCatalogPath: schema.json\nforeignKeys:\n  requireForeignKey:\n    types: [uuid]\n    namePattern: _id$\n    exempt:\n      - namePattern: '^cursor_'\n        reason: one\n      - namePattern: '^cursor_'\n        reason: two\n",
            "duplicate namePattern ^cursor_",
        ),
        (
            "schemaCatalogPath: schema.json\nforbiddenColumnNames:\n  - pattern: ''\n    hint: no\n",
            "forbiddenColumnNames: empty pattern",
        ),
        (
            "schemaCatalogPath: schema.json\nforbiddenColumnNames:\n  - pattern: '   '\n    hint: no\n",
            "forbiddenColumnNames: empty pattern",
        ),
        (
            "schemaCatalogPath: schema.json\nforbiddenColumnNames:\n  - pattern: '['\n    hint: no\n",
            "forbiddenColumnNames: invalid regex",
        ),
        (
            "schemaCatalogPath: schema.json\nforbiddenColumnNames:\n  - pattern: table\n    hint: ' '\n",
            "forbiddenColumnNames: empty hint",
        ),
        (
            "schemaCatalogPath: schema.json\nforbiddenColumnNames:\n  - pattern: table\n    hint: one\n  - pattern: table\n    hint: two\n",
            "duplicate pattern table",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: 'column:a.b'\n    reason: ' '\n",
            "allow: entry column:a.b needs a reason",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: nope\n    reason: because\n",
            "allow: invalid object ref nope",
        ),
        (
            "schemaCatalogPath: schema.json\nallow:\n  - object: 'column:a.b'\n    reason: one\n  - object: 'column:a.b'\n    reason: two\n",
            "allow: duplicate entry column:a.b",
        ),
    ] {
        expect_err(yaml, snippet);
    }
}

#[test]
fn singularizer_applies_overrides_then_suffix_rules() {
    let mut overrides = BTreeMap::new();
    overrides.insert("people".to_string(), "person".to_string());
    overrides.insert("aliases".to_string(), "alias".to_string());
    overrides.insert("statuses".to_string(), "status".to_string());
    let singular = |token: &str| super::singular::singularize(token, &overrides);
    assert_eq!(singular("items"), "item");
    assert_eq!(singular("currencies"), "currency");
    assert_eq!(singular("addresses"), "address");
    assert_eq!(singular("boxes"), "box");
    assert_eq!(singular("batches"), "batch");
    assert_eq!(singular("dishes"), "dish");
    assert_eq!(singular("staff"), "staff");
    assert_eq!(singular("people"), "person");
    assert_eq!(singular("People"), "person");
    assert_eq!(singular("aliases"), "alias");
    assert_eq!(singular("statuses"), "status");
    assert_eq!(
        super::singular::singular_name("order_line_items", &overrides),
        "order_line_item"
    );
    assert_eq!(
        super::singular::singular_name("foo__bars", &overrides),
        "foo__bar"
    );
}

#[test]
fn referenced_column_option_rejects_unknown_keys_and_non_booleans() {
    for (yaml, expected) in [
        (
            "foreignKeys:\n  allowReferencedColumnNames: true\n",
            "unknown field",
        ),
        (
            "foreignKeys:\n  allowReferencedColumnName: sometimes\n",
            "boolean",
        ),
    ] {
        let error = serde_yaml::from_str::<Options>(yaml)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains(expected), "{error}");
    }
}

#[test]
fn name_type_rules_types_keeps_accepting_blank_entries() {
    let options: Options = serde_yaml::from_str(
        "schemaCatalogPath: schema.json\nnameTypeRules:\n  - namePattern: _at$\n    types: [text, '']\n",
    )
    .unwrap();
    assert!(compile(&options, None).is_ok());
}
