use super::{compare_unresolved_type, matches_proven_domain_type, TypeComparison::*};
use crate::catalog::supplement::{tests::load_public_fixture, CatalogTreatment};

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

#[test]
fn repeated_unresolved_names_share_a_binding_across_scalars_and_arrays() {
    let supplement = load_public_fixture("shared-type-lookup.sql", "shared-type-lookup.json");
    let conflicts: Vec<_> = supplement
        .conflicts
        .iter()
        .map(|conflict| {
            (
                conflict.object.as_str(),
                conflict.field,
                conflict.migration.line,
            )
        })
        .collect();
    // The independently impossible other.label_key does not implicate label_id.
    assert_eq!(
        conflicts,
        [
            ("column:public.entries.anchor_id", "dataType", 3),
            ("column:public.entries.nearby_ids", "dataType", 4),
            ("column:public.entries.parent_id", "dataType", 5),
            ("column:public.entries.archived_label_id", "dataType", 7),
        ]
    );
    let sql = supplement.project(CatalogTreatment::Sql).unwrap();
    let columns = &sql.table("entries").unwrap().columns;
    assert!(columns[..3]
        .iter()
        .all(|column| column.type_uncertainty.is_some()));
    let skipped = supplement.project(CatalogTreatment::Skip).unwrap();
    let retained: Vec<_> = skipped
        .table("entries")
        .unwrap()
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(retained, ["label_id", "version"]);
}

#[test]
fn statement_bindings_follow_type_changes_aliases_and_renames() {
    let supplement = load_public_fixture("statement-siblings.sql", "statement-siblings.json");
    let mut conflicts: Vec<_> = supplement
        .conflicts
        .iter()
        .map(|conflict| (conflict.object.as_str(), conflict.field))
        .collect();
    conflicts.sort_unstable();
    assert_eq!(
        conflicts,
        [
            ("column:public.added.first_id", "dataType"),
            ("column:public.added.second_id", "dataType"),
            ("column:public.aliases.owner_ids", "dataType"),
            ("column:public.aliases.payer_ids", "dataType"),
            ("column:public.brackets.second_id", "dataType"),
            ("column:public.builtin_change.first_id", "dataType"),
            ("column:public.builtin_change.second_id", "dataType"),
            ("column:public.builtin_flags.first_id", "dataType"),
            ("column:public.builtin_flags.second_id", "dataType"),
            ("column:public.collision.first_id", "dataType"),
            ("column:public.generated.first_id", "dataType"),
            ("column:public.generated.second_id", "dataType"),
            ("column:public.late_flag.second_id", "dataType"),
            ("column:public.late_owner.second_id", "dataType"),
            ("column:public.phases.first_id", "dataType"),
            ("column:public.phases.second_id", "dataType"),
            ("column:public.quoted.second_id", "dataType"),
            ("column:public.renamed.first_id", "dataType"),
            ("column:public.renamed.second_id", "dataType"),
            ("column:public.retyped.first_id", "dataType"),
            ("column:public.retyped.second_id", "dataType"),
            ("column:public.scalar_proof.second_id", "dataType"),
            ("column:public.suffixed.first_id", "dataType"),
            ("column:public.together.second_id", "dataType"),
            ("column:public.view_chain.first_id", "dataType"),
            ("column:public.view_chain.second_id", "dataType"),
            ("column:public.view_copy.first_id", "dataType"),
            ("column:public.view_copy.second_id", "dataType"),
            ("column:public.witness.second_id", "dataType"),
        ]
    );
    let sql = supplement.project(CatalogTreatment::Sql).unwrap();
    for table in [
        "aliases",
        "builtin_change",
        "builtin_flags",
        "generated",
        "phases",
        "renamed",
        "retyped",
    ] {
        let columns = &sql.table(table).unwrap().columns;
        assert!(
            columns
                .iter()
                .all(|column| column.type_uncertainty.is_some()),
            "{table}"
        );
    }
    let skipped = supplement.project(CatalogTreatment::Skip).unwrap();
    assert_eq!(skipped.table("legacy").unwrap().columns.len(), 13);
    assert_eq!(skipped.table("view_split").unwrap().columns.len(), 2);
    let chain = &skipped.table("view_chain").unwrap().columns;
    assert_eq!(chain.len(), 1);
    assert_eq!(chain[0].name, "revision");
    for table in ["upgraded", "changed_proof"] {
        assert_eq!(skipped.table(table).unwrap().columns.len(), 3, "{table}");
    }
    for table in ["brackets", "quoted", "scalar_proof", "together", "witness"] {
        let columns = &skipped.table(table).unwrap().columns;
        assert_eq!(
            columns.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(),
            ["first_id", "proof"],
            "{table}"
        );
    }
    for (table, retained) in [
        ("late_owner", "first_id"),
        ("late_flag", "first_id"),
        ("collision", "second_id"),
        ("suffixed", "second_id"),
    ] {
        let columns = &skipped.table(table).unwrap().columns;
        assert_eq!(columns.len(), 1, "{table}");
        assert_eq!(columns[0].name, retained, "{table}");
    }
}
