use super::support::{fixtures, load_catalog, Database};
use no_mistakes::codebase::postgres::{CatalogPolicyDetails, PolicyCommand};
use serde_json::{json, Value};

#[test]
fn unique_constraint_definitions_distinguish_ordinary_and_deferred_constraints() {
    let Some(database) = Database::create("facts_unique_defs") else {
        return;
    };
    database.load(&fixtures().join("unique-definitions/schema.sql"));

    let complete_ordinary = database.catalog("unique_defs_ordinary", None);
    let complete_deferred = database.catalog("unique_defs_deferred", None);
    let ordinary =
        &complete_ordinary["tables"]["accounts"]["uniqueConstraints"]["accounts_email_key"];
    let deferred =
        &complete_deferred["tables"]["accounts"]["uniqueConstraints"]["accounts_email_key"];
    assert_eq!(ordinary["columns"], json!(["email"]));
    assert_eq!(deferred["columns"], json!(["email"]));

    let live_ordinary = database.query(
        "SET search_path = pg_catalog, unique_defs_ordinary; \
         SELECT pg_get_constraintdef(c.oid) FROM pg_constraint c \
         JOIN pg_class r ON r.oid = c.conrelid \
         JOIN pg_namespace n ON n.oid = r.relnamespace \
         WHERE n.nspname = 'unique_defs_ordinary' AND r.relname = 'accounts' AND c.conname = 'accounts_email_key'",
    );
    let live_deferred = database.query(
        "SET search_path = pg_catalog, unique_defs_deferred; \
         SELECT pg_get_constraintdef(c.oid) FROM pg_constraint c \
         JOIN pg_class r ON r.oid = c.conrelid \
         JOIN pg_namespace n ON n.oid = r.relnamespace \
         WHERE n.nspname = 'unique_defs_deferred' AND r.relname = 'accounts' AND c.conname = 'accounts_email_key'",
    );
    assert_eq!(ordinary["definition"], live_ordinary.trim());
    assert_eq!(deferred["definition"], live_deferred.trim());
    assert_eq!(ordinary["definition"], "UNIQUE (email)");
    assert_eq!(
        deferred["definition"],
        "UNIQUE (email) DEFERRABLE INITIALLY DEFERRED"
    );
    assert_ne!(ordinary["definition"], deferred["definition"]);

    let dir = tempfile::tempdir().unwrap();
    let ordinary_out = database.generate(
        "unique_defs_ordinary",
        None,
        &dir.path().join("complete-ordinary.json"),
    );
    assert!(ordinary_out.status.success());
    let deferred_out = database.generate(
        "unique_defs_deferred",
        None,
        &dir.path().join("complete-deferred.json"),
    );
    assert!(deferred_out.status.success());
    let loaded_ordinary = load_catalog(dir.path(), "complete-ordinary.json");
    let loaded_deferred = load_catalog(dir.path(), "complete-deferred.json");
    assert_eq!(
        loaded_ordinary
            .table("accounts")
            .unwrap()
            .unique_constraints[0]
            .definition
            .as_deref(),
        Some("UNIQUE (email)")
    );
    assert_eq!(
        loaded_deferred
            .table("accounts")
            .unwrap()
            .unique_constraints[0]
            .definition
            .as_deref(),
        Some("UNIQUE (email) DEFERRABLE INITIALLY DEFERRED")
    );

    // Ordering-only catalogs must not include unique constraint definitions.
    for schema in ["unique_defs_ordinary", "unique_defs_deferred"] {
        let ordering = database.catalog(schema, Some("ordering"));
        assert_eq!(
            ordering["tables"]["accounts"]["uniqueConstraints"]["accounts_email_key"],
            json!({ "columns": ["email"] }),
            "{schema}: ordering-only unique constraint must remain unchanged"
        );
    }
    let ordering_out = database.generate(
        "unique_defs_deferred",
        Some("ordering"),
        &dir.path().join("ordering.json"),
    );
    assert!(ordering_out.status.success());
    let loaded_ordering = load_catalog(dir.path(), "ordering.json");
    assert_eq!(
        loaded_ordering
            .table("accounts")
            .unwrap()
            .unique_constraints[0]
            .definition,
        None
    );
}

#[test]
fn row_security_policy_details_match_pg_policies() {
    let Some(database) = Database::create("facts_policy_details") else {
        return;
    };
    database.load(&fixtures().join("policy-details/schema.sql"));

    let complete = database.catalog("rls_details_demo", None);
    let rls = &complete["tables"]["records"]["rowSecurity"];
    assert_eq!(rls["enabled"], true);
    assert_eq!(rls["forced"], true);

    let pg_policies_json = database.query(
        "SET search_path = pg_catalog, rls_details_demo; \
         SELECT jsonb_object_agg(quote_ident(policyname), jsonb_build_object( \
           'command', lower(cmd), \
           'roles', to_jsonb(roles), \
           'using', qual, \
           'withCheck', with_check \
         )) FROM pg_policies WHERE schemaname = 'rls_details_demo' AND tablename = 'records'",
    );
    let expected: Value = serde_json::from_str(pg_policies_json.trim()).unwrap();
    let expected_map = expected.as_object().unwrap();
    let actual_commands = rls["policies"].as_object().unwrap();
    let actual_details = rls["policyDetails"].as_object().unwrap();
    assert_eq!(actual_commands.len(), expected_map.len());
    assert_eq!(actual_details.len(), expected_map.len());

    for (policy_name, expected_entry) in expected_map {
        assert_eq!(
            actual_commands[policy_name], expected_entry["command"],
            "{policy_name}: command"
        );
        assert_eq!(
            actual_details[policy_name]["roles"], expected_entry["roles"],
            "{policy_name}: roles"
        );
        assert_eq!(
            actual_details[policy_name]["using"], expected_entry["using"],
            "{policy_name}: using"
        );
        assert_eq!(
            actual_details[policy_name]["withCheck"], expected_entry["withCheck"],
            "{policy_name}: withCheck"
        );
    }

    assert_eq!(actual_details["public_select"]["roles"], json!(["public"]));
    assert!(actual_details["public_select"]["using"].is_string());
    assert_eq!(actual_details["public_select"]["withCheck"], Value::Null);

    assert_eq!(
        actual_details["reader_insert"]["roles"],
        json!(["nm_test_rls_reader"])
    );
    assert_eq!(actual_details["reader_insert"]["using"], Value::Null);
    assert!(actual_details["reader_insert"]["withCheck"].is_string());

    assert_eq!(
        actual_details["\"Mixed.Policy\""]["roles"],
        json!(["NmTestRlsWriter", "nm_test_rls_reader"])
    );
    assert_ne!(
        actual_details["\"Mixed.Policy\""]["using"],
        actual_details["\"Mixed.Policy\""]["withCheck"]
    );

    assert_eq!(
        actual_details["omitted_predicates"],
        json!({
            "roles": ["nm_test_rls_reader"],
            "using": null,
            "withCheck": null,
        })
    );
    assert_eq!(
        actual_details["default_public_delete"]["roles"],
        json!(["public"])
    );
    assert_eq!(
        actual_details["default_public_delete"]["withCheck"],
        Value::Null
    );

    let no_policies = &complete["tables"]["no_policies"]["rowSecurity"];
    assert_eq!(no_policies["policies"], json!({}));
    assert_eq!(no_policies["policyDetails"], json!({}));

    let dir = tempfile::tempdir().unwrap();
    let out = database.generate("rls_details_demo", None, &dir.path().join("complete.json"));
    assert!(out.status.success());
    let loaded = load_catalog(dir.path(), "complete.json");
    let loaded_rls = loaded.relation_row_security("records").unwrap();
    assert_eq!(
        loaded_rls.policies["\"Mixed.Policy\""],
        PolicyCommand::Update
    );
    let details = loaded_rls.policy_details.as_ref().unwrap();
    assert_eq!(
        details["omitted_predicates"],
        CatalogPolicyDetails {
            roles: vec!["nm_test_rls_reader".to_string()],
            using: None,
            with_check: None,
        }
    );
    assert_eq!(
        loaded
            .relation_row_security("no_policies")
            .unwrap()
            .policy_details
            .as_ref()
            .map(|m| m.len()),
        Some(0)
    );

    // Ordering-only catalogs must not include rowSecurity.
    let ordering = database.catalog("rls_details_demo", Some("ordering"));
    assert!(ordering["tables"]["records"].get("rowSecurity").is_none());
    assert!(ordering["tables"]["no_policies"]
        .get("rowSecurity")
        .is_none());
}
