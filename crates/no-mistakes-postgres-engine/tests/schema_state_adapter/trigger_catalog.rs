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
