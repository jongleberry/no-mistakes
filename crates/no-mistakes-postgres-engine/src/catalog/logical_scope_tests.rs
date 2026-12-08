use super::SchemaCatalog;
use std::path::PathBuf;

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/catalog-logical-scope")
}

#[test]
fn logical_tables_keep_nested_parents_without_hiding_public_leaf_facts() {
    let json = std::fs::read_to_string(fixture_root().join("with-local-leaf/schema.json")).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    assert!(catalog.tables().any(|table| table.name == "BadLeaf"));
    let logical = catalog
        .logical_tables()
        .map(|table| table.name.as_str())
        .collect::<Vec<_>>();
    assert!(!logical.contains(&"BadLeaf"));
    assert!(logical.contains(&"accounts"));
    assert!(logical.contains(&"parent_accounts"));
    assert!(logical.contains(&"nested_events_2026"));
}

#[test]
fn catalog_allow_entries_require_a_complete_object_identity() {
    let malformed = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/catalog-logical-scope/malformed-object-refs.json"
    ));
    let objects: Vec<String> = serde_json::from_str(malformed).unwrap();
    for object in objects {
        assert!(
            object.parse::<super::CatalogObjectRef>().is_err(),
            "accepted incomplete allow entry {object:?}"
        );
    }
}

#[test]
fn malformed_trigger_targets_and_functions_supply_no_catalog_identity() {
    let malformed = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/catalog-logical-scope/malformed-triggers.json"
    ));
    let definitions: Vec<String> = serde_json::from_str(malformed).unwrap();
    for definition in definitions {
        assert!(
            super::trigger::parse_trigger(&definition).is_err(),
            "accepted incomplete trigger definition {definition:?}"
        );
    }
}

#[test]
fn trigger_function_evidence_is_specific_to_the_table_and_trigger_name() {
    let catalog = SchemaCatalog::from_json(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/catalog-logical-scope/baseline/schema.json"
    )))
    .unwrap();
    let accounts = catalog.table("accounts").unwrap();
    let trigger = &accounts.triggers[0];
    let functions = super::trigger_functions::TriggerFunctions::new(&catalog);
    assert!(functions.resolve(accounts, trigger).is_some());

    let mut unrecorded_trigger = trigger.clone();
    unrecorded_trigger.name.push_str("_unrecorded");
    assert!(functions.resolve(accounts, &unrecorded_trigger).is_none());

    let mut unrecorded_table = accounts.clone();
    unrecorded_table.name.push_str("_unrecorded");
    assert!(functions.resolve(&unrecorded_table, trigger).is_none());
}

#[test]
fn replayed_view_trigger_preserves_instead_of_timing() {
    use super::model::{TriggerEvent, TriggerTiming};
    use super::trigger::ParsedTrigger;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState};

    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/ddl-5414-trigger-catalog/05_instead_of_view.sql"
    )));
    let state = SchemaState::from_named_files(&[("05_instead_of_view.sql", &facts)]);
    let view = state.relation("public", "incoming_events_view").unwrap();
    let trigger = ParsedTrigger::from_schema(&view.triggers["store_incoming_event"]).unwrap();
    assert_eq!(trigger.timing, TriggerTiming::InsteadOf);
    assert_eq!(trigger.events, [TriggerEvent::Insert]);
    assert!(trigger.for_each_row);
    assert_eq!(trigger.function, "store_event");
}

#[test]
fn replayed_trigger_accepts_a_serialized_condition_without_the_outer_wrapper() {
    use super::trigger::ParsedTrigger;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState, SchemaTrigger};

    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/ddl-5414-trigger-catalog/01_dollar_quoted_when.sql"
    )));
    let state = SchemaState::from_named_files(&[("01_dollar_quoted_when.sql", &facts)]);
    let table = state.relation("public", "observed").unwrap();
    let trigger = &table.triggers["observes_payload"];
    let mut serialized = serde_json::to_value(trigger).unwrap();
    let condition = &mut serialized["ast"]["condition"];
    *condition = condition["Nested"]["Nested"].take();
    assert!(condition.is_object());
    let restored: SchemaTrigger = serde_json::from_value(serialized).unwrap();
    let projected = ParsedTrigger::from_schema(&restored).unwrap();
    assert_eq!(
        projected.when.as_deref(),
        Some("NEW.payload = $condition$)$condition$")
    );
}

#[test]
fn replayed_trigger_normalizes_unquoted_arguments_and_rejects_other_quote_styles() {
    use super::trigger::ParsedTrigger;
    use no_mistakes_postgres_sql::{extract_migration_facts, SchemaState, SchemaTrigger};

    let facts = extract_migration_facts(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-state/ddl-trigger-arguments/1_supported.sql"
    )));
    let state = SchemaState::from_named_files(&[("1_supported.sql", &facts)]);
    let table = state.relation("public", "argument_examples").unwrap();
    let serialized = serde_json::to_value(&table.triggers["records_values"]).unwrap();
    let project = |quote: serde_json::Value| {
        let mut edited = serialized.clone();
        let ident = &mut edited["ast"]["exec_body"]["func_desc"]["args"][0]["data_type"]["Custom"]
            [0][0]["Identifier"];
        ident["quote_style"] = quote;
        ident["value"] = "MixedCase".into();
        let restored: SchemaTrigger = serde_json::from_value(edited).unwrap();
        ParsedTrigger::from_schema(&restored)
    };
    assert!(project("\"".into()).is_some());
    assert!(project(serde_json::Value::Null).is_some());
    assert!(project("`".into()).is_none());
}
