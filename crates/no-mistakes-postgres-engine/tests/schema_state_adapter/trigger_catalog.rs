use super::load_state;
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog, TriggerEvent, TriggerTiming};

#[test]
fn static_trigger_conditions_keep_closing_parentheses_inside_dollar_quoted_values() {
    let state = load_state("ddl-5414-trigger-catalog", &["01_dollar_quoted_when.sql"]);
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Complete);
    let table = catalog.table("observed").unwrap();
    assert_eq!(table.triggers.len(), 1);
    let trigger = &table.triggers[0];
    assert_eq!(trigger.name, "observes_payload");
    assert_eq!(trigger.timing, TriggerTiming::After);
    assert_eq!(trigger.events, [TriggerEvent::Update]);
    assert_eq!(trigger.update_columns, ["payload"]);
    assert!(trigger.for_each_row);
    assert_eq!(trigger.function, "observe");
    assert_eq!(trigger.arguments, ["quoted argument"]);
    assert_eq!(
        trigger.when.as_deref(),
        Some("(NEW.payload = $condition$)$condition$)")
    );
}

#[test]
fn an_unproven_materialized_view_index_makes_the_catalog_partial() {
    let state = load_state(
        "ddl-5414-trigger-catalog",
        &["02_unknown_materialized_index.sql"],
    );
    assert!(state.opaque_statements.is_empty());
    let relation = state.relation("public", "indexed_view").unwrap();
    assert!(relation.view.as_ref().unwrap().has_proven_definition());
    assert!(!relation.coverage.indexes.is_proven());
    let catalog = SchemaCatalog::from_schema_state(&state, Some("public")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Partial);
    assert!(catalog.view_query("indexed_view").is_some());
}

#[test]
fn replacing_a_row_trigger_projects_all_statement_events_and_the_new_arguments() {
    const SETUP: &str = "03_event_modes.sql";
    const REPLACEMENT: &str = "04_replace_event_modes.sql";
    let before = load_state("ddl-5414-trigger-catalog", &[SETUP]);
    let catalog = SchemaCatalog::from_schema_state(&before, Some("public")).unwrap();
    let original = &catalog.table("event_table").unwrap().triggers[0];
    assert_eq!(original.timing, TriggerTiming::Before);
    assert_eq!(original.events, [TriggerEvent::Update]);
    assert_eq!(original.update_columns, ["Target Column"]);
    assert!(original.for_each_row);

    let after = load_state("ddl-5414-trigger-catalog", &[SETUP, REPLACEMENT]);
    let catalog = SchemaCatalog::from_schema_state(&after, Some("public")).unwrap();
    assert_eq!(catalog.coverage(), CatalogCoverage::Complete);
    let triggers = &catalog.table("event_table").unwrap().triggers;
    assert_eq!(triggers.len(), 1);
    let replacement = &triggers[0];
    assert_eq!(replacement.name, "multi_event");
    assert_eq!(replacement.timing, TriggerTiming::After);
    assert_eq!(replacement.events.len(), 4);
    for event in [
        TriggerEvent::Insert,
        TriggerEvent::Delete,
        TriggerEvent::Update,
        TriggerEvent::Truncate,
    ] {
        assert!(replacement.events.contains(&event));
    }
    assert_eq!(replacement.update_columns, ["Target Column"]);
    assert!(!replacement.for_each_row);
    assert_eq!(replacement.function, "observe_event");
    assert_eq!(replacement.arguments, ["second"]);
    assert_eq!(replacement.when, None);
}
