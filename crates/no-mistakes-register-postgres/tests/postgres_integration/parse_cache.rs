use no_mistakes_core::codebase::check_facts::{
    collect_check_facts, collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::{
    schema::{RuleDef, RuleScope},
    NoMistakesConfig,
};
use no_mistakes_register_postgres::CheckFactMapPostgresExt as _;
use no_mistakes_register_postgres::CheckFileFactsPostgresExt as _;
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn check_fact_collection_parses_each_path_once() {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/shared-facts/fixture"),
    );
    let helper = normalize_path(&root.join("src/helper.ts"));
    let widget = normalize_path(&root.join("src/widget.tsx"));
    no_mistakes_core::ast::begin_parse_count(&root);
    no_mistakes_core::ast::with_request_parse_cache(|| {
        let facts = collect_check_facts(
            &root,
            vec![helper.clone(), widget.clone()],
            CheckFactPlan {
                imports: true,
                ..CheckFactPlan::default()
            },
        );
        assert!(facts.ts.get(&helper).is_some());
        assert!(facts.ts.get(&widget).is_some());
        assert_eq!(
            no_mistakes_core::ast::request_parse_cache_len(),
            0,
            "parallel check fact collection evicts per-file parse cache entries"
        );
    });
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    assert_eq!(counts.get(&helper), Some(&1), "{counts:#?}");
    assert_eq!(counts.get(&widget), Some(&1), "{counts:#?}");
}

#[test]
fn embedded_and_helper_projection_share_the_single_ts_parse() {
    let saved =
        no_mistakes_core::test_support::rule_fixture_root("postgres-require-query-annotation")
            .join("helper-tracing-shared-snapshots");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&saved);
    let root = normalize_path(fixture.path());
    let paths = ["src/query.mts", "src/db.mts"].map(|name| normalize_path(&root.join(name)));
    no_mistakes_core::ast::begin_parse_count(&root);
    let facts = collect_check_facts(
        &root,
        paths.to_vec(),
        CheckFactPlan {
            imports: true,
            symbols: true,
            embedded_sql: true,
            query_annotation: true,
            embedded_sql_options: vec![
                no_mistakes_register_postgres::postgres::EmbeddedSqlOptions::configured(
                    "@app/db",
                    &[],
                ),
            ],
            ..Default::default()
        },
    );
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    for path in paths {
        assert_eq!(counts.get(&path), Some(&1), "{counts:#?}");
        let file = facts.ts.get(&path).unwrap();
        assert!(file.symbols.is_some());
        assert_eq!(file.postgres().embedded_sql.len(), 1);
        assert_eq!(file.postgres().query_annotation.len(), 1);
    }
}

#[test]
fn annotation_projects_only_its_profile_without_losing_imported_helper_calls() {
    let saved =
        no_mistakes_core::test_support::rule_fixture_root("postgres-require-query-annotation")
            .join("helper-tracing-reachability");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&saved);
    let root = normalize_path(fixture.path());
    let files = no_mistakes_core::codebase::ts_source::discover_visible_paths(&root);
    let mut config = NoMistakesConfig::default();
    for (rule, options) in [
        (
            "postgres-require-query-annotation",
            "importSpecifier: '@app/db'\ninclude: ['src/helper.mts']\nunanalyzableSql: ignore",
        ),
        (
            "postgres-conflict-ordering",
            "importSpecifier: '@app/db'\nexecutorNames: [write]",
        ),
        (
            "postgres-require-query-annotation",
            "importSpecifier: '@app/db'\ninclude: ['src/idle.mts']\nunanalyzableSql: ignore",
        ),
    ] {
        config.rules.push(RuleDef {
            rule: rule.into(),
            scope: Some(RuleScope::Repository),
            options: serde_yaml::from_str(options).unwrap(),
            ..Default::default()
        });
    }
    let mut plan = CheckFactPlan {
        embedded_sql: true,
        embedded_sql_options:
            no_mistakes_register_postgres::postgres::configured_embedded_sql_options_for_checks(
                &config,
            )
            .unwrap(),
        ..Default::default()
    };
    no_mistakes_register_postgres::postgres::configure_prepared_postgres_plan(
        std::path::Path::new("/repo"),
        &config,
        &mut plan,
    )
    .unwrap();
    no_mistakes_register_postgres::postgres::assign_prepared_embedded_sql_options(
        &config, &mut plan,
    )
    .unwrap();
    assert_eq!(plan.embedded_sql_options.len(), 2);
    assert_eq!(plan.query_annotation_options.as_ref().unwrap().len(), 1);
    let sources = Arc::new(no_mistakes_core::codebase::ts_source::SourceStore::new(
        Arc::new(no_mistakes_core::codebase::ts_source::FileInventory::from_paths(&files)),
    ));
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files.clone(),
        Vec::new(),
        plan,
        None,
        Arc::clone(&sources),
    );
    let helper = normalize_path(&root.join("src/helper.mts"));
    let helper_facts = facts.ts.get(&helper).unwrap();
    assert_eq!(helper_facts.postgres().embedded_sql.len(), 2);
    assert_eq!(helper_facts.postgres().query_annotation.len(), 1);
    assert_eq!(
        helper_facts.postgres().query_annotation[0].0.executor_names,
        ["query", "read", "write"]
    );
    let annotation_profile = &helper_facts.postgres().query_annotation[0].0;
    let call_span = helper_facts
        .postgres()
        .embedded_sql
        .iter()
        .find(|(profile, _)| profile.as_ref() == annotation_profile)
        .unwrap()
        .1
        .call_spans[0];
    assert_eq!(
        facts.query_annotation_prefix(&helper, annotation_profile, call_span),
        Some(&Some("SELECT 1".to_string()))
    );
}

#[test]
fn low_heads_and_executor_projection_share_one_parse_without_evaluation() {
    let saved =
        no_mistakes_core::test_support::rule_fixture_root("postgres-require-query-annotation")
            .join("low-heads");
    let fixture = no_mistakes_core::test_support::materialize_saved_fixture(&saved);
    let root = normalize_path(fixture.path());
    let path = normalize_path(&root.join("root.mts"));
    let profile = no_mistakes_register_postgres::postgres::EmbeddedSqlOptions::configured(
        "@bench/db",
        &["read".into()],
    );
    no_mistakes_core::ast::begin_parse_count(&root);
    let facts = collect_check_facts(
        &root,
        vec![path.clone()],
        CheckFactPlan {
            query_annotation_heads: true,
            embedded_sql_options: vec![profile.clone()],
            ..Default::default()
        },
    );
    let counts = no_mistakes_core::ast::finish_parse_count(&root);
    assert_eq!(counts.get(&path), Some(&1), "{counts:#?}");

    let file = facts.ts.get(&path).expect("parsed file facts");
    assert!(file.ts.module_bindings.is_some());
    assert_eq!(file.postgres().embedded_sql.len(), 1);
    assert_eq!(file.postgres().embedded_sql[0].0.as_ref(), &profile);
    assert!(!file.postgres().embedded_sql[0].1.call_spans.is_empty());
    let heads = file
        .postgres()
        .query_annotation_heads
        .as_ref()
        .expect("low-head projection");
    assert!(file.postgres().embedded_sql[0]
        .1
        .call_spans
        .iter()
        .any(|span| heads.accepts(*span)));
    assert!(
        file.postgres().query_annotation.is_empty(),
        "helper evaluator is skipped"
    );
}

mod prepared;
