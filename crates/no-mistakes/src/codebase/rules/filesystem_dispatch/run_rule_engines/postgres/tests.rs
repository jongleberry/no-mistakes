use super::rules::*;
use super::*;
use crate::codebase::rules::postgres_bounded_statements::RULE_ID as BOUNDED_STATEMENTS_RULE;
use crate::codebase::rules::postgres_conflict_ordering::RULE_ID as CONFLICT_RULE;
use crate::codebase::rules::postgres_explicit_columns::RULE_ID as EXPLICIT_COLUMNS_RULE;
use crate::codebase::rules::postgres_no_offset::RULE_ID as NO_OFFSET_RULE;
use crate::codebase::rules::postgres_required_predicates::RULE_ID as REQUIRED_PREDICATES_RULE;
use crate::codebase::ts_source::FileInventory;

#[test]
fn missing_facts_use_the_file_checkers() {
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let config = NoMistakesConfig::default();
    let files: &[PathBuf] = &[];
    for rule_id in [
        POSTGRES_JSON_RELATION_IDS,
        POSTGRES_SQL_STATEMENT_POLICY,
        POSTGRES_NO_TEST_STATE_MUTATION,
        CONFLICT_RULE,
        REQUIRED_PREDICATES_RULE,
        EXPLICIT_COLUMNS_RULE,
        BOUNDED_STATEMENTS_RULE,
        NO_OFFSET_RULE,
        POSTGRES_IDEMPOTENT_INSERT,
    ] {
        assert!(run(
            rule_id,
            Path::new("."),
            &config,
            files,
            &sources,
            None,
            None
        )
        .is_some());
    }
    assert!(crate::codebase::rules::postgres_hooks::registered_fallback(
        Path::new("."),
        &config,
        files
    )
    .unwrap()
    .is_empty());
    let catalog = crate::codebase::postgres::SchemaCatalog::default();
    let rule = crate::config::v2::schema::RuleDef::default();
    let hooks = &crate::codebase::rules::postgres_hooks::CORE_RULES.catalog_incomplete_warnings;
    assert!((hooks.finite_text_first_unknown_type)(&catalog, &rule).is_none());
    assert!(!(hooks.table_shape_checks_column_types)(&rule));
    assert!((hooks.lifecycle_first_unknown_type)(&catalog, &rule, &|_| true).is_none());
    assert!(!(hooks.catalog_counts_trigger_functions_unresolved)(
        &catalog, &rule
    ));
}

#[test]
fn prepared_facts_use_the_fact_checkers() {
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let config = NoMistakesConfig::default();
    let files: &[PathBuf] = &[];
    let facts = CheckFactMap::default();
    for rule_id in [
        POSTGRES_JSON_RELATION_IDS,
        POSTGRES_SQL_STATEMENT_POLICY,
        POSTGRES_NO_TEST_STATE_MUTATION,
        REQUIRED_PREDICATES_RULE,
        EXPLICIT_COLUMNS_RULE,
        BOUNDED_STATEMENTS_RULE,
        NO_OFFSET_RULE,
    ] {
        assert!(run(
            rule_id,
            Path::new("."),
            &config,
            files,
            &sources,
            Some(&facts),
            None
        )
        .is_some());
    }
}

#[path = "behavior_tests.rs"]
mod behavior;
