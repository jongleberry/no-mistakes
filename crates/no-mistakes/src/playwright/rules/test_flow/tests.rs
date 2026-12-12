use super::check_prepared;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::NoMistakesConfig;
use std::path::Path;

#[test]
fn missing_prepared_inputs_are_a_failure_in_both_check_modes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/fixture");
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(
        "../../../../../../test-cases/check-runner/playwright-test-flow/fixture/.no-mistakes.yml"
    ))
    .unwrap();
    let session = AnalysisSession::new(None);
    let facts = CheckFactMap::default();
    let sources =
        crate::codebase::ts_source::VisiblePathSnapshot::new(&root).source_store_for(&root);

    let error = check_prepared(&root, &config, &facts, None, None, &session, &sources).unwrap_err();
    assert!(error.to_string().contains("canonical import graph"));

    session.enable_partial_checks();
    let findings = check_prepared(&root, &config, &facts, None, None, &session, &sources).unwrap();
    assert!(findings.is_empty());
    let failures = session.check_failures();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].consumer, super::RULE_ID);
}

#[test]
fn missing_prepared_spec_facts_report_the_relative_file() {
    use crate::codebase::check_outcome::CheckFailure;
    use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
    use crate::codebase::ts_resolver::TsConfig;
    use crate::codebase::ts_source::VisiblePathSnapshot;

    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/batch");
    let fixture = crate::test_support::materialize_saved_fixture(&fixture);
    let root = fixture.path().canonicalize().unwrap();
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let prepared = crate::playwright::rules::prepare(&root, None, &config)
        .unwrap()
        .unwrap();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph =
        DepGraph::build_with_plan(&root, &tsconfig, GraphBuildPlan::imports_and_workspace())
            .unwrap();
    let session = AnalysisSession::new(None);
    session.enable_partial_checks();
    let sources = VisiblePathSnapshot::new(&root).source_store_for(&root);

    let findings = check_prepared(
        &root,
        &config,
        &CheckFactMap::default(),
        Some(&prepared),
        Some(&graph),
        &session,
        &sources,
    )
    .unwrap();
    assert!(findings.is_empty());
    assert_eq!(
        session.check_failures(),
        [CheckFailure {
            consumer: super::RULE_ID.into(),
            file: Some("e2e/scoped.spec.ts".into()),
            property: None,
            message: "prepared Playwright spec facts are unavailable".into(),
        }]
    );
}

#[test]
fn flow_and_graph_share_the_prepared_selection_and_limit_semantics_to_its_dependencies() {
    use crate::codebase::check_facts::{
        collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
    };
    use crate::codebase::ts_source::{facts::TsFactPlan, VisiblePathSnapshot};
    use crate::diagnostics::{with_observer, InvocationObserver};
    use std::sync::Arc;

    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/batch");
    let fixture = crate::test_support::materialize_saved_fixture(&fixture);
    let root = fixture.path().canonicalize().unwrap();
    let config = crate::config::v2::load_v2_config(&root, None).unwrap();
    let prepared = crate::playwright::rules::prepare(&root, None, &config)
        .unwrap()
        .unwrap();
    let plan = prepared.fact_plan();
    assert_eq!(plan.paths().count(), 0, "flow consumes no occurrence facts");
    let visible = VisiblePathSnapshot::new(&root);
    let paths = visible.paths_for(&root).to_vec();
    let observer = InvocationObserver::with_progress(true, false);
    let session = AnalysisSession::new(Some(Arc::clone(&observer)));
    let facts = with_observer(Some(Arc::clone(&observer)), || {
        collect_check_facts_with_graph_files_playwright_sources_and_session(
            &session,
            &root,
            (paths.clone(), paths),
            CheckFactPlan {
                playwright_test_flow: true,
                graph: TsFactPlan::imports(),
                ..CheckFactPlan::default()
            },
            Some(plan),
            visible.source_store_for(&root),
        )
    });
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("playwright.flow_semantic_files"),
        Some(&2),
        "only the selected spec and registrar need semantics, even with connected setup"
    );
    assert!(facts
        .ts
        .get(&root.join("unrelated/disconnected.ts"))
        .unwrap()
        .playwright_test_flow
        .is_none());
    assert!(facts
        .ts
        .get(&root.join("support/registrar.ts"))
        .unwrap()
        .fixture_initializers
        .is_some());
    let crate::codebase::check_outcome::Prerequisite::Ready(settings) =
        &prepared.selections[0].settings
    else {
        panic!("the saved fixture has a configured Playwright selection");
    };
    let (cached, exact_warnings) = facts.playwright_test_selection(settings).unwrap();
    assert!(cached
        .iter()
        .any(|file| file.path == root.join("e2e/outside.spec.ts")));
    assert!(facts
        .ts
        .get(&root.join("e2e/scoped.spec.ts"))
        .unwrap()
        .playwright
        .is_none());
    assert!(facts
        .ts
        .get(&root.join("e2e/outside.spec.ts"))
        .unwrap()
        .playwright
        .is_none());
    let (for_graph, _) =
        crate::playwright::analysis::pipeline_setup::discover_playwright_test_files(
            &root,
            settings,
            Some(&facts),
            &visible,
        )
        .unwrap();
    assert!(Arc::ptr_eq(cached, &for_graph));

    let by_project = CheckFactMap {
        playwright_test_files_by_project: Arc::clone(&facts.playwright_test_files_by_project),
        playwright_matcher_warnings: Arc::clone(&facts.playwright_matcher_warnings),
        ..CheckFactMap::default()
    };
    let (fallback, warnings) =
        crate::playwright::analysis::pipeline_setup::discover_playwright_test_files(
            &root,
            settings,
            Some(&by_project),
            &visible,
        )
        .unwrap();
    assert!(Arc::ptr_eq(cached, &fallback));
    assert_eq!(warnings.as_slice(), exact_warnings.as_slice());
}

#[test]
fn one_flow_application_shares_its_filter_across_projects() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/fixture");
    let config = crate::config::v2::load_v2_config(
        &root,
        Some(&root.join(".no-mistakes-shared-filter.yml")),
    )
    .unwrap();
    let scopes = super::path_filters(&root, &config).unwrap();
    assert!(std::sync::Arc::ptr_eq(
        &scopes[&Some("browser".to_owned())][0],
        &scopes[&Some("other".to_owned())][0],
    ));
}
