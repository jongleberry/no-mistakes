use super::{compare_unresolved_type, matches_proven_domain_type, TypeComparison::*};

#[test]
fn proven_domain_comparison_uses_catalog_scope_and_array_shape() {
    let fixture =
        include_str!("../../../../../../../fixtures/postgres/supplement/proven-domain-types.json");
    let cases: Vec<(String, String, Option<String>, Option<bool>)> =
        serde_json::from_str(fixture).unwrap();
    for (domain, observed, schema, expected) in cases {
        assert_eq!(
            matches_proven_domain_type(&domain, &observed, schema.as_deref()),
            expected,
            "{domain} compared to {observed} in {schema:?}",
        );
    }
}

#[test]
fn generated_builtin_array_names_use_catalog_identity() {
    let fixture =
        include_str!("../../../../../../../fixtures/postgres/supplement/builtin-array-names.json");
    let (observed, distinct, alias): (&str, &str, &str) = serde_json::from_str(fixture).unwrap();
    let search_path = ["public".to_owned(), "pg_catalog".to_owned()];
    assert_eq!(
        compare_unresolved_type(distinct, observed, Some(&search_path), Some("public")),
        Different
    );
    assert_eq!(
        compare_unresolved_type(alias, observed, Some(&search_path), Some("public")),
        Unresolved
    );
}

#[test]
fn matching_observations_preserve_type_identity_and_array_shape() {
    let search_path = ["public".to_owned()];
    for (authored, observed, schema, expected) in [
        ("account_id", "other.account_id", None, Different),
        ("account_id", "account_id", Some("other"), Different),
        ("account_id", "pg_catalog.account_id", None, Unresolved),
        ("account_id", "pg_temp.account_id", None, Unresolved),
        ("account_id", "account_id", None, Unresolved),
        ("account_state[]", "public.account_state[]", None, Same),
        ("public.account_id", "account_id", Some("public"), Same),
        ("public.account_id", "account_id", Some("other"), Different),
        ("public.account_id", "uuid", Some("public"), Different),
        ("public.account_id", "other.account_id", None, Different),
        (
            "_account_state_1_1",
            "public.account_state[]",
            None,
            Different,
        ),
        (
            "__account_state_1_1",
            "public.account_state[]",
            None,
            Unresolved,
        ),
        ("account_state[]", "public.account_state", None, Different),
        ("public.account_id", "account_id", None, Unresolved),
        ("public._account_state", "account_state[]", None, Unresolved),
        (
            "public._account_state",
            "account_state[]",
            Some("public"),
            Unresolved,
        ),
        ("account_state[]", "public._account_state", None, Unresolved),
        (
            "account_state[]",
            "public.__account_state_1",
            None,
            Unresolved,
        ),
        (
            "public._account_state",
            "account_state[]",
            Some("other"),
            Different,
        ),
        ("public._account_state", "public._account_state", None, Same),
        (
            "account_state[]",
            "public._account_state_01",
            None,
            Different,
        ),
        (
            "account_state[]",
            r#"public."_account_state_+1""#,
            None,
            Different,
        ),
        (
            "public._different_state",
            "account_state[]",
            Some("public"),
            Different,
        ),
        (r#""public"."account_id""#, "public.account_id", None, Same),
    ] {
        assert_eq!(
            compare_unresolved_type(authored, observed, Some(&search_path), schema),
            expected,
            "{authored} compared to {observed} in {schema:?}",
        );
    }
}

#[test]
fn a_role_dependent_search_path_cannot_exclude_a_schema() {
    let search_path = ["$user".to_owned(), "public".to_owned()];
    assert_eq!(
        compare_unresolved_type("account_id", "audit.account_id", Some(&search_path), None),
        Unresolved
    );
}

#[test]
fn an_implicit_path_can_observe_a_role_schema_type() {
    assert_eq!(
        compare_unresolved_type("account_id", "audit.account_id", None, None),
        Unresolved
    );
    assert_eq!(
        compare_unresolved_type("account_id", "account_id", None, Some("public")),
        Same
    );
    assert_eq!(
        compare_unresolved_type("account_id", "audit.account_id", Some(&[]), None),
        Different
    );
}
