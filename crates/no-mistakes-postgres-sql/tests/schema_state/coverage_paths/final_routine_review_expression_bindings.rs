fn replay(fixture: &str) -> SchemaState {
    let loaded = load_sql_files(&fixture_dir("edge-cases"), &[fixture]);
    SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)])
}

#[test]
fn a_later_overload_cannot_supply_the_binding_of_an_existing_check() {
    let state = replay("review_check_binding_time.sql");
    for name in ["checks", "inherited", "copied"] {
        let table = state.relation("check_overload", name).unwrap();
        assert!(!table.coverage.constraints.is_proven(), "{name}");
        assert!(table.coverage.columns.is_proven(), "{name}");
        assert_eq!(
            table
                .check_constraints
                .keys()
                .map(String::as_str)
                .collect::<Vec<_>>(),
            ["checks_id_check"],
            "{name}"
        );
    }
}

#[test]
fn routine_oid_constants_bind_in_sql_standard_bodies_and_defaults() {
    let loaded = load_sql_files(
        &fixture_dir("ddl-review-routine-oid"),
        &["1_setup.sql", "2_drop.sql"],
    );
    let before = SchemaState::from_named_files(&[(&loaded[0].0, &loaded[0].1)]);
    for name in ["bound_by_oid", "bound_oid_default"] {
        assert!(before.functions.keys().any(|key| key.name == name));
    }
    let after = SchemaState::from_named_files(&[
        (&loaded[0].0, &loaded[0].1),
        (&loaded[1].0, &loaded[1].1),
    ]);
    for name in ["bound_by_oid", "bound_oid_default"] {
        assert!(
            !after.functions.keys().any(|key| key.name == name),
            "{name}"
        );
    }
    for name in [
        "oid_name_candidate",
        "oid_signature_candidate",
        "oid_numeric_candidate",
        "oid_null_control",
        "oid_sentinel_control",
        "oid_zero_control",
        "oid_string_control",
    ] {
        let proven = after
            .functions
            .iter()
            .find(|(key, _)| key.name == name)
            .unwrap()
            .1
            .has_proven_identity();
        assert_eq!(proven, name.ends_with("_control"), "{name}");
    }
}

#[test]
fn physical_numeric_and_time_aliases_bind_to_enums_before_catalog_types() {
    let state = replay("review_physical_alias_lookup.sql");
    let columns = &state
        .relation("public", "physical_aliases")
        .unwrap()
        .columns;
    assert_eq!(columns.len(), 9);
    for (column, type_name) in columns
        .iter()
        .zip(["int2", "int4", "float4", "float8", "timetz"])
    {
        assert_eq!(
            column
                .enum_type
                .as_ref()
                .map(|(schema, name)| (schema.as_str(), name.as_str())),
            Some(("alias_lookup", type_name))
        );
    }
    assert!(columns[5..].iter().all(|column| column.enum_type.is_none()));
}
