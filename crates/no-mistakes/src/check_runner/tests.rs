use super::enabled::{fact_plan, integration_configured, EnabledChecks};
use super::*;
use crate::check_parallel::DomainResults;
use domain_tasks::{
    err_codebase, err_filesystem_rules, err_integration, err_queues, err_react, err_rules,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

mod architecture;
mod config_path;
mod consumers;
mod domain_tasks;
mod integration_gitignore;
mod nextjs_raw_source_scope;
mod parse_cache;
mod playwright_discovery;
#[cfg(feature = "test-instrumentation")]
mod prepared_parser_cache;
mod prepared_tsconfig;
mod tsconfig_catalog;

fn run_all(
    root: PathBuf,
    config_path: Option<PathBuf>,
    tsconfig_path: Option<PathBuf>,
) -> anyhow::Result<CheckResults> {
    super::run_all_with_evidence(root, config_path, tsconfig_path, false, false)
}

#[test]
fn disabled_filesystem_check_returns_no_findings_without_dispatching_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");
    let config = no_mistakes::config::v2::NoMistakesConfig::default();
    let snapshot = no_mistakes::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &[]);
    let task = crate::check_tasks::run_filesystem_rules_check_with_facts(
        &root,
        &config,
        false,
        &[],
        no_mistakes::codebase::rules::filesystem_dispatch::PreparedFilesystemRuleInputs {
            dependency_graph: None,
            session: None,
            snapshot: &snapshot,
            next_config_resolver: None,
            vitest_catalog: None,
            sources: snapshot.source_store_for(&root),
            workflow_documents: None,
            tsconfig_gate_project_inputs: None,
            config_path: None,
        },
        None,
        false,
    )
    .unwrap();

    assert!(task.findings.is_empty());
}

#[cfg(feature = "test-instrumentation")]
#[test]
fn run_all_rejects_timed_out_facts_before_running_rules() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/facts-and-filesystem/fixture");
    let config = root.join(".no-mistakes.yml");
    let _deadline =
        no_mistakes::invocation::install_test_deadline(std::time::Duration::ZERO).unwrap();

    let error = match run_all(root, Some(config), None) {
        Ok(_) => panic!("timed-out fact collection unexpectedly ran rules"),
        Err(error) => error,
    };

    assert_eq!(
        no_mistakes::invocation::timeout_exit_code(&error),
        Some(124)
    );
}

#[test]
fn run_all_constructs_one_canonical_root_snapshot() {
    let source = concat!(
        include_str!("prepared.rs"),
        include_str!("prepared/session_entry.rs")
    );

    assert_eq!(source.matches("session.visible_paths(root)").count(), 1);
    assert_eq!(source.matches("VisiblePathSnapshot::new").count(), 0);
    assert_eq!(source.matches("discover_visible_paths").count(), 0);
}

#[test]
fn run_codebase_check_propagates_unique_exports_errors() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/unique-exports-basic/fixture");
    let missing_config = root.join("missing.no-mistakes.yml");
    let error = run_all(root, Some(missing_config), None)
        .err()
        .expect("expected missing config error");

    assert!(error.to_string().contains("missing.no-mistakes.yml"));
}

#[test]
fn run_all_surfaces_react_enabled_config_errors() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/react-config-error/fixture");
    let config = root.join(".no-mistakes.yml");

    let err = run_all(root, Some(config), None)
        .err()
        .expect("expected react config error");

    let message = err.to_string();
    assert!(message.contains(".no-mistakes.yml"), "{message}");
    assert!(message.contains("reactTraits.assertNoFetch"), "{message}");
}

#[test]
fn run_all_surfaces_invalid_unique_exports_option_types() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/invalid-unique-exports-options");

    let message = run_all(root, None, None)
        .err()
        .expect("invalid options must abort check")
        .to_string();

    assert!(message.contains("invalid options for rule `unique-exports`"));
    assert!(message.contains("options.uniqueAcrossTypesAndValues"));
    assert!(message.contains("string"));
    assert!(message.contains("expected a boolean"));
}

#[test]
fn run_all_propagates_integration_check_error() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/integration-tests/missing-config/fixture");
    let config = root.join(".no-mistakes.yml");

    let report = run_all(root, Some(config), None).unwrap();
    assert!(report
        .incomplete
        .iter()
        .any(|failure| { failure.consumer == "integration" && !failure.message.is_empty() }));
}

#[test]
fn integration_configured_covers_vitest_and_playwright_suites() {
    let empty = no_mistakes::config::v2::NoMistakesConfig::default();
    assert!(!integration_configured(&empty));

    let mut vitest = no_mistakes::config::v2::NoMistakesConfig::default();
    vitest.tests.vitest.projects.insert(
        "web".to_string(),
        no_mistakes::config::v2::schema::TestProjectPolicy {
            integration_suites: BTreeMap::from([(
                "openai".to_string(),
                vec!["openai".to_string()],
            )]),
            ..Default::default()
        },
    );
    assert!(integration_configured(&vitest));

    let mut playwright = no_mistakes::config::v2::NoMistakesConfig::default();
    playwright.tests.playwright.projects.insert(
        "e2e".to_string(),
        no_mistakes::config::v2::schema::TestProjectPolicy {
            integration_suites: BTreeMap::from([("aws".to_string(), vec!["aws".to_string()])]),
            ..Default::default()
        },
    );
    assert!(integration_configured(&playwright));
}

#[test]
fn empty_analysis_keeps_requested_report_evidence() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-runner/empty");
    let report = super::run_all_with_sql_verdicts(root, None, None, true, true, true).unwrap();
    assert!(report.rules.is_empty());
    assert!(report.incomplete.is_empty());
    let evidence = report.runner_config_deadlines.as_ref().unwrap();
    assert_eq!(evidence.len(), 2);
    assert!(evidence.iter().all(|runner| runner.configs.is_empty()));
    let json = super::results::json_value(&report);
    assert_eq!(
        json["runnerConfigDeadlines"],
        serde_json::json!([
            {"framework": "playwright", "status": "notRequested", "configs": []},
            {"framework": "vitest", "status": "notRequested", "configs": []},
        ])
    );
    for key in ["sqlVerdicts", "suppressed"] {
        assert_eq!(json[key], serde_json::json!([]), "{key}");
    }
}

mod domain_errors;
