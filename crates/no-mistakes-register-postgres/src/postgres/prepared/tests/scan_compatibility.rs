use crate::postgres::EmbeddedSqlOptions;
use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::SqlFactContext as _;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use std::path::PathBuf;

#[test]
fn unspecified_and_empty_profile_scans_keep_direct_plan_projections() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/prepared-projection-scope"),
    );
    let path = root.join("src/a.ts");
    let profile = EmbeddedSqlOptions::configured("@db/a", &["query".into()]);
    for explicit_empty in [false, true] {
        let mut plan = CheckFactPlan {
            embedded_sql: true,
            embedded_sql_options: vec![profile.clone()],
            postgres_dml: true,
            postgres_fragments: true,
            ..Default::default()
        };
        // Library callers without declared rule scans historically request all
        // projections; an empty explicit scan list keeps that compatibility.
        if explicit_empty {
            plan.embedded_sql_rule_ids
                .insert(profile.clone().into(), vec![]);
        }
        let sources =
            no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
        let facts = collect_check_facts_with_graph_files_playwright_and_sources(
            &root,
            vec![path.clone()],
            vec![],
            plan,
            None,
            sources,
        );
        let statements = facts.postgres_statements(&path, Some(&profile)).unwrap();
        assert_eq!(statements.len(), 1);
        assert!(!statements[0].offset_uses.is_empty());
        assert!(!facts
            .postgres_fragments(&path, &profile)
            .unwrap()
            .is_empty());
    }
}

#[test]
fn catalog_counts_complexity_projects_only_catalog_count_scans() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-catalog-counts/fixture/sql-triggers"),
    );
    let path = root.join("src/embedded.ts");
    let counts = EmbeddedSqlOptions::configured("@example/db", &["query".into()]);
    let other = EmbeddedSqlOptions::configured("@example/other", &["query".into()]);
    let scan = |rule_id| {
        no_mistakes_core::codebase::postgres_analysis::scans::EmbeddedSqlRuleScan::new(
            rule_id,
            &[],
            &[],
        )
        .unwrap()
    };
    let plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options: vec![counts.clone(), other.clone()],
        postgres_embedded_query_complexity: true,
        embedded_sql_rule_ids: [
            (counts.clone().into(), vec![scan("postgres-catalog-counts")]),
            (other.clone().into(), vec![scan("postgres-no-offset")]),
        ]
        .into_iter()
        .collect(),
        ..Default::default()
    };
    let sources =
        no_mistakes_core::codebase::rules::source_store_for_files(std::slice::from_ref(&path));
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        vec![path.clone()],
        vec![],
        plan,
        None,
        sources,
    );
    let statements = facts.postgres_statements(&path, Some(&counts)).unwrap();
    assert!(statements.iter().any(|file| {
        file.plan_queries.iter().any(|plan| {
            plan.query
                .kinds
                .contains(&no_mistakes_postgres_sql::SqlQueryComplexity::Materialized)
        })
    }));
    assert!(facts.postgres_statements(&path, Some(&other)).is_err());
}
