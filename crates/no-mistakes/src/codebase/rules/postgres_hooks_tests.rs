use super::{registered_fallback, CORE_RULES};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{SchemaCatalog, SqlStatementFileFacts};
use crate::codebase::rules::rule_set::{
    PostgresEmptyReplayRequest, PostgresFilesystemRequest, PostgresGraphRequest,
};
use crate::codebase::rules::run::GraphRuleRequest;
use crate::codebase::ts_source::{FileInventory, SourceStore};
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

#[test]
fn core_rules_fallbacks_return_inert_defaults() {
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let config = NoMistakesConfig::default();
    let files: &[PathBuf] = &[];
    let facts = CheckFactMap::default();
    let rule = RuleDef::default();
    let catalog = SchemaCatalog::default();

    assert!(registered_fallback(Path::new("."), &config, files)
        .unwrap()
        .is_empty());
    let fs_request = || PostgresFilesystemRequest {
        rule_id: "postgres-no-offset",
        root: Path::new("."),
        config: &config,
        files,
        sources: &sources,
        facts: Some(&facts),
        import_scope: None,
        defer_suppression: false,
    };
    assert!((CORE_RULES.run_filesystem)(fs_request()).is_none());
    assert!((CORE_RULES.run_diagnostics)(fs_request()).is_none());

    let graph_req = GraphRuleRequest::for_test(Path::new("."), &config, &facts, None);
    let projection = OnceLock::new();
    let mut findings = Vec::new();
    let mut advisories = Vec::new();
    (CORE_RULES.run_graph)(
        PostgresGraphRequest {
            request: &graph_req,
            prepared_graph: None,
            session: None,
            projection: &projection,
        },
        &mut findings,
        &mut advisories,
    )
    .unwrap();
    assert!(findings.is_empty() && advisories.is_empty());

    let incomplete = &CORE_RULES.catalog_incomplete_warnings;
    assert!((incomplete.finite_text_first_unknown_type)(&catalog, &rule).is_none());
    assert!(!(incomplete.table_shape_checks_column_types)(&rule));
    assert!((incomplete.lifecycle_first_unknown_type)(&catalog, &rule, &|_| true).is_none());
    assert!(!(incomplete.catalog_counts_trigger_functions_unresolved)(
        &catalog, &rule
    ));

    assert!((CORE_RULES.lock_inventory.require_standalone_application)(&config).is_err());
    assert!((CORE_RULES.lock_inventory.collect_inventory)(
        Path::new("."),
        &config,
        files,
        &sources,
        &facts
    )
    .is_err());

    let mut embedded = crate::codebase::postgres::EmbeddedSqlOptions::default();
    (CORE_RULES.sql_shape_policy.configure_embedded_profile)(&mut embedded, &[]);
    assert!((CORE_RULES.sql_shape_policy.run_prepared)(
        Path::new("."),
        &config,
        files,
        &sources,
        &facts
    )
    .unwrap()
    .is_empty());

    let replay = PostgresEmptyReplayRequest {
        root: Path::new("."),
        config: &config,
        rule: &rule,
        files,
        sources: &sources,
        facts: &facts,
        catalog: &catalog,
    };
    assert!((CORE_RULES.empty_replay_finding)(&replay, &[])
        .unwrap()
        .is_none());
    let matcher = (CORE_RULES.test_state_mutation_matcher)(&rule, false).unwrap();
    assert!(!matcher(Path::new("a.ts"), "a.ts"));
    assert_eq!(
        (CORE_RULES.benchmark_bounds)(&SqlStatementFileFacts::default(), &catalog),
        0
    );

    assert!(
        (CORE_RULES.unanalyzable_schema_diagnostics)(Path::new("."), &config, files, &facts)
            .unwrap()
            .findings
            .is_empty()
    );
    assert!((CORE_RULES.unanalyzable_schema_diagnostics_for_rule)(
        Path::new("."),
        &config,
        files,
        &facts,
        "postgres-fk-index"
    )
    .unwrap()
    .findings
    .is_empty());
    assert!((CORE_RULES.undeclared_executors_check)(
        Path::new("."),
        &config,
        "postgres-no-offset",
        files,
        &facts
    )
    .unwrap()
    .is_empty());
}
