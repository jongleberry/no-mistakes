use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::rules::RuleFinding;
use no_mistakes::codebase::ts_resolver::{normalize_path, TsConfig, TsConfigCatalog};
use no_mistakes::config::v2::NoMistakesConfig;
use no_mistakes::playwright::rules::{
    configured, fact_plan_for_consumers, prepare, PlaywrightFactConsumers, PreparedPlaywrightRules,
    PLAYWRIGHT_COVERAGE, PLAYWRIGHT_UNIQUE_TEST_IDS,
};
use no_mistakes_core::codebase::rules::{
    run_check, run_check_with_config_and_facts_and_playwright, run_check_with_facts,
    PreparedRulesCheck,
};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn test_case_fixture(path: &str) -> PathBuf {
    let mut parts = path.splitn(3, '/');
    let category = parts.next().unwrap_or(path);
    let sub = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    let mut p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases")
        .join(category)
        .join(sub)
        .join("fixture");
    if !rest.is_empty() {
        p = p.join(rest);
    }
    normalize_path(&p)
}

#[test]
fn run_check_executes_playwright_rules() {
    let root = test_case_fixture("check-runner/playwright-unique-test-ids");
    let findings = run_check(&root, None, None).unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding.rule == PLAYWRIGHT_UNIQUE_TEST_IDS));
}

#[test]
fn run_check_with_facts_executes_playwright_rules() {
    let root = test_case_fixture("check-runner/playwright-unique-test-ids");
    let facts = CheckFactMap::default();
    let findings = run_check_with_facts(&root, None, None, &facts).unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding.rule == PLAYWRIGHT_UNIQUE_TEST_IDS));
}

#[test]
fn run_check_with_facts_propagates_playwright_rule_errors() {
    let root = test_case_fixture("check-runner/playwright-missing-config");
    let config_path = root.join(".no-mistakes.yml");
    let facts = CheckFactMap::default();
    let error = run_check_with_facts(&root, Some(&config_path), None, &facts).unwrap_err();
    assert!(error
        .to_string()
        .contains("Playwright config does not exist"));
}

fn playwright_coverage_check(
    root: &Path,
    prepared_playwright: Option<&PreparedPlaywrightRules>,
) -> Vec<RuleFinding> {
    let config = no_mistakes::config::v2::load_v2_config(root, None).unwrap();
    assert!(configured(&config), "fixture must enable a Playwright rule");
    let shared = CheckFactMap::default();
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        ..Default::default()
    };
    let catalog = TsConfigCatalog::forced(root, tsconfig.clone(), None);
    run_check_with_config_and_facts_and_playwright(PreparedRulesCheck {
        session: AnalysisSession::disabled(),
        root,
        config_path: None,
        tsconfig_path: None,
        shared: &shared,
        prepared_playwright,
        config: &config,
        prepared_graph: None,
        prepared_tsconfig: &tsconfig,
        prepared_tsconfig_catalog: &catalog,
        prepared_vitest_projects: None,
        prepared_playwright_projects: None,
        inferred_roots: None,
        sources: None,
    })
    .unwrap()
}

#[test]
fn independent_playwright_runs_without_prepared_rules() {
    let root = test_case_fixture("nextjs-coverage/uncovered");
    let findings = playwright_coverage_check(&root, None);
    assert!(findings
        .iter()
        .any(|finding| finding.rule == PLAYWRIGHT_COVERAGE));
}

#[test]
fn independent_playwright_runs_with_prepared_rules() {
    let root = test_case_fixture("nextjs-coverage/uncovered");
    let config = no_mistakes::config::v2::load_v2_config(&root, None).unwrap();
    let prepared = prepare(&root, None, &config)
        .unwrap()
        .expect("uncovered fixture should prepare Playwright rules");
    let findings = playwright_coverage_check(&root, Some(&prepared));
    assert!(findings
        .iter()
        .any(|finding| finding.rule == PLAYWRIGHT_COVERAGE));
}

#[test]
fn playwright_fact_plan_reuses_the_session_snapshot() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/playwright-route-edges-v2/fixture");
    let observer = no_mistakes::diagnostics::InvocationObserver::new(true);
    let _guard = no_mistakes::diagnostics::InvocationGuard::install(Arc::clone(&observer));
    let session = AnalysisSession::new(Some(Arc::clone(&observer)));
    let snapshot = session.visible_paths(&root);
    let plan = fact_plan_for_consumers(
        &root,
        None,
        &NoMistakesConfig::default(),
        PlaywrightFactConsumers {
            graph_selectors: true,
            graph_routes: true,
        },
        Some(snapshot.as_ref()),
    )
    .unwrap();

    assert!(plan.is_some());
    let work = observer.snapshot().work;
    assert_eq!(
        work.get("discovery.requests").copied(),
        Some(1),
        "{work:#?}"
    );
    assert_eq!(
        work.get("discovery.cache_hits").copied().unwrap_or(0),
        0,
        "{work:#?}"
    );
    assert_eq!(work.get("discovery.roots").copied(), Some(1), "{work:#?}");
}

#[test]
fn run_all_keeps_playwright_graph_files_outside_filesystem_skips() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-graph-ignores-filesystem-skip/fixture");
    let config = root.join(".no-mistakes.yml");
    let results =
        no_mistakes::check_runner::run_all_with_evidence(root, Some(config), None, false, false)
            .unwrap();

    assert!(!results.rules.iter().any(|finding| {
        finding.rule == PLAYWRIGHT_COVERAGE && finding.target.as_deref() == Some("data-testid=save")
    }));
    assert!(results.rules.iter().any(|finding| {
        finding.rule == PLAYWRIGHT_COVERAGE
            && finding.target.as_deref() == Some("data-testid=delete")
    }));
}
