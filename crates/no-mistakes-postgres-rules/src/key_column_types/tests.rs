use super::{compile, text::display_type, Options, RULE_ID};

const PATH: &str = "schemaCatalogPath: schema.json\n";

fn expect_err(yaml: &str, snippet: &str) {
    let options: Options = serde_yaml::from_str(yaml).unwrap();
    let error = match compile(&options, None) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("expected config error containing {snippet}"),
    };
    assert!(error.contains(&format!("{RULE_ID} option")), "{error}");
    assert!(error.contains(snippet), "{error}");
}

#[test]
fn validates_required_types_duplicates_flags_and_constraint_allow_entries() {
    expect_err("", "schemaCatalogPath: required");
    expect_err(
        &format!("{PATH}allowedTypes: []\n"),
        "allowedTypes: required and nonempty",
    );
    expect_err(
        &format!("{PATH}allowedTypes: [uuid, ' UUID ']\n"),
        "duplicate entry UUID",
    );
    expect_err(
        &format!("{PATH}allowedTypes: [uuid, ' ']\n"),
        "entries must be nonempty",
    );
    expect_err(
        &format!("{PATH}allowedTypes: [uuid]\ncheckPrimaryKeys: false\ncheckForeignKeys: false\n"),
        "at least one must be true",
    );
    expect_err(
        &format!("{PATH}allowedTypes: [uuid]\nallow:\n  - object: 'column:orders.id'\n    reason: not a constraint\n"),
        "expected a constraint object ref",
    );
    expect_err(
        &format!("{PATH}allowedTypes: [uuid]\nallow:\n  - object: 'constraint:'\n    reason: invalid ref\n"),
        "invalid object ref",
    );
    expect_err(
        &format!("{PATH}allowedTypes: [uuid]\nallow:\n  - object: 'constraint:orders.orders_pkey'\n    reason: ' '\n"),
        "needs a reason",
    );
    expect_err(
        &format!("{PATH}allowedTypes: [uuid]\nallow:\n  - object: 'constraint:orders.orders_pkey'\n    reason: one\n  - object: 'constraint:orders.orders_pkey'\n    reason: two\n"),
        "duplicate entry",
    );
}

#[test]
fn display_type_only_strips_numeric_character_varying_modifiers() {
    assert_eq!(display_type("character varying(32)"), "character varying");
    assert_eq!(
        display_type("character varying(foo)"),
        "character varying(foo)"
    );
    assert_eq!(display_type("numeric(10,2)"), "numeric(10,2)");
    assert_eq!(display_type("custom(12"), "custom(12");
}
