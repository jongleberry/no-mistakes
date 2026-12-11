#[test]
fn alias_shape_accepts_generated_foreign_keys_defaults_and_checks() {
    let mut generated = bare(vec![
        column("id", "uuid"),
        column("customer_id", "uuid"),
        with_expression(column("shadow_id", "uuid"), Some("customer_id"), None),
    ]);
    generated.foreign_keys = vec![foreign_key(&["customer_id"])];
    assert!(alias::alias_matches(&generated, "shadow_id"));

    let mut default = bare(vec![
        column("id", "uuid"),
        with_expression(column("copy_id", "uuid"), None, Some("(id)")),
    ]);
    default.primary_key = Some(vec!["id".to_string()]);
    assert!(alias::alias_matches(&default, "copy_id"));

    let mut checks = bare(vec![column("id", "uuid"), column("parent_id", "uuid")]);
    checks.check_constraints = vec![CatalogCheck {
        name: "orders_parent_id_check".to_string(),
        definition: "CHECK ((parent_id = id))".to_string(),
        validated: false,
    }];
    assert!(alias::alias_matches(&checks, "parent_id"));
    checks.check_constraints[0].definition = "CHECK((Parent_ID = ID))".to_string();
    assert!(alias::alias_matches(&checks, "parent_id"));
    checks.check_constraints[0].definition =
        "CHECK ((parent_id = id AND status = 'ok'))".to_string();
    assert!(alias::alias_matches(&checks, "parent_id"));
}

#[test]
fn alias_shape_rejects_calls_casts_negation_and_unparsed_checks() {
    let mut table = bare(vec![
        column("id", "uuid"),
        column("title", "text"),
        with_expression(column("owner_id", "uuid"), Some("now()"), None),
    ]);
    assert!(!alias::alias_matches(&table, "owner_id"));
    assert!(!alias::alias_matches(&table, "missing"));
    table.columns[2].generated_expression = Some("(parent_id)::uuid".to_string());
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.columns[2].generated_expression = Some("lower(parent_id)".to_string());
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.columns[2].generated_expression = Some("title".to_string());
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.columns[2].generated_expression = Some("ID".to_string());
    assert!(alias::alias_matches(&table, "owner_id"));
    table.columns[2].generated_expression = None;
    table.check_constraints = vec![CatalogCheck {
        name: "not_a_check".to_string(),
        definition: "NOT (owner_id = id)".to_string(),
        validated: true,
    }];
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.check_constraints[0].definition = "CHECK (((owner_id = id) = false))".to_string();
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.check_constraints[0].definition = "CHECK ((owner_id = id OR status = 'ok'))".to_string();
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.check_constraints[0].definition = "checkpoint ((owner_id = id))".to_string();
    assert!(!alias::alias_matches(&table, "owner_id"));
    table.check_constraints[0].definition = "not sql".to_string();
    assert!(!alias::alias_matches(&table, "owner_id"));
}

#[test]
fn catalog_key_names_match_exactly_and_unquoted_sql_folds() {
    assert!(alias::is_identity(&Some(" A ".to_string())));
    assert!(alias::is_identity(&Some("by default".to_string())));
    assert!(alias::is_identity(&Some("always".to_string())));
    assert!(!alias::is_identity(&Some("generated".to_string())));
    assert!(!alias::is_identity(&None));
    let mut table = bare(vec![
        column("id", "uuid"),
        column("ID", "uuid"),
        column("customer_id", "uuid"),
    ]);
    table.foreign_keys = vec![foreign_key(&["customer_id"])];
    assert!(alias::is_primary_key(&table, "id"));
    assert!(!alias::is_primary_key(&table, "ID"));
    assert!(alias::is_foreign_key(&table, "customer_id"));
    assert!(!alias::is_foreign_key(&table, "Customer_ID"));

    let mut copy = bare(vec![
        column("id", "uuid"),
        column("ID", "uuid"),
        with_expression(column("copy_id", "uuid"), Some("ID"), None),
    ]);
    assert!(alias::alias_matches(&copy, "copy_id"));
    copy.columns[2].generated_expression = Some("\"ID\"".to_string());
    assert!(!alias::alias_matches(&copy, "copy_id"));

    let mut quoted = bare(vec![
        column("ID", "uuid"),
        with_expression(column("copy_id", "uuid"), Some("\"ID\""), None),
    ]);
    quoted.primary_key = Some(vec!["ID".to_string()]);
    assert!(alias::alias_matches(&quoted, "copy_id"));
    quoted.columns[1].generated_expression = Some("id".to_string());
    assert!(!alias::alias_matches(&quoted, "copy_id"));
}

#[test]
fn multibyte_prefixes_do_not_panic() {
    let shape = types::type_shape("éééééé");
    assert_eq!(shape.element, "éééééé");
    assert_eq!(shape.depth, 0);
    assert_eq!(types::type_shape("PG_CATALOG.UUID").element, "uuid");
    let mut table = bare(vec![column("id", "uuid"), column("parent_id", "uuid")]);
    table.check_constraints = vec![CatalogCheck {
        name: "wide".to_string(),
        definition: "ééé ((parent_id = id))".to_string(),
        validated: true,
    }];
    assert!(!alias::alias_matches(&table, "parent_id"));
}
