use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::test_support::from_raw_maps;
use no_mistakes_core::codebase::rules::rule_set::PostgresGraphRequest;
use no_mistakes_core::codebase::rules::run::GraphRuleRequest;
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_core::config::v2::NoMistakesConfig;
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

fn invalid_filter_config(rule: &str, options: &str) -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: rule.to_string(),
        scope: Some(RuleScope::Repository),
        include: vec!["[".to_string()],
        options: serde_yaml::from_str(options).unwrap(),
        ..Default::default()
    });
    config
}

fn run_graph(
    config: &NoMistakesConfig,
    with_graph: bool,
) -> anyhow::Result<Vec<crate::RuleFinding>> {
    let root = Path::new("/repo");
    let shared = CheckFactMap::default();
    let graph = from_raw_maps(root.to_path_buf(), HashMap::new(), HashMap::new());
    let mut request = GraphRuleRequest::for_test(root, config, &shared, None);
    if with_graph {
        request.dependency_graph = Some(&graph);
    }
    let projection = OnceLock::new();
    let mut findings = Vec::new();
    let mut advisories = Vec::new();
    crate::graph_rules::collect(
        PostgresGraphRequest {
            request: &request,
            prepared_graph: None,
            session: None,
            projection: &projection,
        },
        &mut findings,
        &mut advisories,
    )?;
    Ok(findings)
}

#[test]
#[should_panic(expected = "postgres-no-mutable-sql-registry requires canonical graph")]
fn mutable_registry_requires_canonical_graph() {
    let config = invalid_filter_config(
        "postgres-no-mutable-sql-registry",
        "importSpecifier: \"@example/db\"",
    );
    let _ = run_graph(&config, false);
}

#[test]
#[should_panic(expected = "postgres-no-unbounded-sql-identifier requires canonical graph")]
fn unbounded_identifier_requires_canonical_graph() {
    let config = invalid_filter_config(
        "postgres-no-unbounded-sql-identifier",
        "importSpecifier: \"@example/db\"",
    );
    let _ = run_graph(&config, false);
}

#[test]
fn sql_fragment_escape_runs_without_canonical_graph() {
    let config = invalid_filter_config(
        "postgres-sql-fragment-escape",
        "importSpecifier: \"@example/db\"",
    );
    let error = run_graph(&config, false).expect_err("invalid filter still fails without a graph");
    assert!(
        error.to_string().contains("include contains invalid glob"),
        "{error:#}"
    );
}

#[test]
fn sql_fragment_escape_without_a_session_keeps_an_empty_report() {
    let mut config = NoMistakesConfig::default();
    config.rules.push(RuleDef {
        rule: "postgres-sql-fragment-escape".to_string(),
        scope: Some(RuleScope::Repository),
        options: serde_yaml::from_str("{}").unwrap(),
        ..Default::default()
    });
    let findings =
        run_graph(&config, false).expect("an empty tag list still runs without a session");
    assert!(findings.is_empty());
}

#[test]
fn propagates_sql_cross_file_filter_errors() {
    for rule in [
        "postgres-no-mutable-sql-registry",
        "postgres-no-unbounded-sql-identifier",
        "postgres-sql-fragment-escape",
    ] {
        let config = invalid_filter_config(rule, "importSpecifier: \"@example/db\"");
        let error = run_graph(&config, true).expect_err("invalid graph rule must fail");
        assert!(
            error.to_string().contains("include contains invalid glob"),
            "{rule}: {error:#}"
        );
    }
}

#[test]
fn fragment_escape_skips_when_graph_prerequisite_failed_with_partial_checks_off() {
    use no_mistakes_core::codebase::analysis_session::AnalysisSession;
    use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactPlan};
    use no_mistakes_core::codebase::check_outcome::CheckFailure;
    use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig, TsConfigCatalog};
    use no_mistakes_core::codebase::ts_source::facts::TsFactPlan;
    use no_mistakes_core::config::v2::load_v2_config;
    use std::path::PathBuf;

    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-cases");
    let root =
        normalize_path(&fixtures.join("rules/postgres-sql-fragment-escape/fixtures/missing-load"));
    let config = load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let shared = collect_check_facts(
        &root,
        vec![root.join("columns.ts"), root.join("relevant.ts")],
        CheckFactPlan {
            graph: TsFactPlan {
                imports: true,
                value_flow: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let session = AnalysisSession::disabled();
    assert!(!session.partial_checks_enabled());
    let prerequisite = CheckFailure::new(
        crate::postgres_sql_fragment_escape::RULE_ID,
        "graph build failed",
    );
    session.record_check_failure(prerequisite.clone());
    assert!(!session.check_consumer_ready(crate::postgres_sql_fragment_escape::RULE_ID));

    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let catalog = TsConfigCatalog::forced(&root, tsconfig, None);
    let mut request = GraphRuleRequest::for_test(&root, &config, &shared, None);
    request.tsconfig_catalog = Some(&catalog);
    let projection = OnceLock::new();
    let mut findings = Vec::new();
    let mut advisories = Vec::new();
    crate::graph_rules::collect(
        PostgresGraphRequest {
            request: &request,
            prepared_graph: None,
            session: Some(&session),
            projection: &projection,
        },
        &mut findings,
        &mut advisories,
    )
    .expect("skipped consumer does not re-fail");
    assert!(findings.is_empty());
    assert!(advisories.is_empty());
    assert_eq!(session.check_failures(), vec![prerequisite]);
}

#[test]
fn failed_registry_consumer_skips_dispatch_without_a_graph() {
    assert_failed_consumer_skips_dispatch(crate::postgres_no_mutable_sql_registry::RULE_ID);
}

#[test]
fn failed_identifier_consumer_skips_dispatch_without_a_graph() {
    assert_failed_consumer_skips_dispatch(crate::postgres_no_unbounded_sql_identifier::RULE_ID);
}

fn assert_failed_consumer_skips_dispatch(consumer: &str) {
    use no_mistakes_core::codebase::analysis_session::AnalysisSession;
    use no_mistakes_core::codebase::check_outcome::CheckFailure;

    let root = Path::new("/repo");
    let config = invalid_filter_config(consumer, "importSpecifier: \"@example/db\"");
    let shared = CheckFactMap::default();
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let recorded = CheckFailure {
        consumer: consumer.into(),
        file: Some(root.join("broken.ts")),
        property: None,
        message: "canonical graph input could not be parsed".into(),
    };
    session.record_check_failure(recorded.clone());
    let request = GraphRuleRequest::for_test(root, &config, &shared, None);
    let projection = OnceLock::new();
    let mut findings = Vec::new();
    let mut advisories = Vec::new();
    crate::graph_rules::collect(
        PostgresGraphRequest {
            request: &request,
            prepared_graph: None,
            session: Some(&session),
            projection: &projection,
        },
        &mut findings,
        &mut advisories,
    )
    .unwrap();
    assert!(findings.is_empty(), "{consumer}");
    assert!(advisories.is_empty(), "{consumer}");
    assert_eq!(session.check_failures(), vec![recorded], "{consumer}");
}
