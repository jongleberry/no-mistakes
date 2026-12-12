use super::{type_spelling_is_builtin, EnumTypeKey};

#[test]
fn unquoted_builtin_spellings_are_not_enum_types() {
    for spelling in [
        "text",
        "bool",
        "bigint",
        "double precision",
        "int",
        "dec",
        "decimal",
        "float",
        "numeric(10,2)",
        "character varying(32)",
        "timestamp(3) with time zone",
    ] {
        assert!(type_spelling_is_builtin(spelling), "{spelling}");
    }
}

#[test]
fn quoted_or_qualified_spellings_can_name_enum_types() {
    for spelling in [
        "\"bigint\"",
        "\"numeric(10,2)\"",
        "public.text",
        "row_state",
    ] {
        assert!(!type_spelling_is_builtin(spelling), "{spelling}");
    }
}

#[test]
fn type_spelling_parsing_defaults_only_enum_names_to_the_observed_schema() {
    assert_eq!(
        EnumTypeKey::parse_type_spelling("row_state", "public"),
        Some(EnumTypeKey::new("public", "row_state"))
    );
    assert_eq!(
        EnumTypeKey::parse_type_spelling("\"bigint\"", "public"),
        Some(EnumTypeKey::new("public", "bigint"))
    );
    assert_eq!(EnumTypeKey::parse_type_spelling("bigint", "public"), None);
}

#[test]
fn catalog_key_parsing_preserves_exact_case() {
    let key = EnumTypeKey::parse("public.RowState", "public");
    assert_eq!(key.schema(), "public");
    assert_eq!(key.name(), "RowState");
}

#[test]
fn rendering_qualifies_only_when_the_bare_key_would_hide_the_enum() {
    assert_eq!(
        EnumTypeKey::new("public", "row_state").render(Some("public")),
        "row_state"
    );
    assert_eq!(
        EnumTypeKey::new("public", "row_state").render(None),
        "public.row_state"
    );
    assert_eq!(
        EnumTypeKey::new("public", "text").render(Some("public")),
        "public.text"
    );
    assert_eq!(
        EnumTypeKey::new("public", "bigint").render(Some("public")),
        "\"bigint\""
    );
}
