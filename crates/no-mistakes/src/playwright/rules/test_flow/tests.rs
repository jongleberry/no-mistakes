use super::check_prepared;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::config::v2::NoMistakesConfig;
use std::path::Path;

#[path = "tests/review_fixes.rs"]
mod review_fixes;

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
            Default::default(),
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
            Default::default(),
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

#[test]
fn disallowed_navigation_target_patterns_validate_and_merge() {
    let empty: super::Options =
        serde_yaml::from_str("disallowedNavigationTargetPatterns: [\"\"]\n").unwrap();
    assert!(empty
        .compile_policy()
        .unwrap_err()
        .to_string()
        .contains("must be non-empty"));

    let invalid: super::Options =
        serde_yaml::from_str("disallowedNavigationTargetPatterns: [\"[unclosed\"]\n").unwrap();
    assert!(invalid
        .compile_policy()
        .unwrap_err()
        .to_string()
        .contains("disallowedNavigationTargetPatterns regex"));

    let a: super::Options = serde_yaml::from_str(
        "maxNavigationsPerTest: 3\ndisallowedNavigationTargetPatterns: [\"\\\\.json$\"]\n",
    )
    .unwrap();
    let b: super::Options = serde_yaml::from_str(
        "maxNavigationsPerTest: 1\ndisallowedNavigationTargetPatterns: [\"\\\\.json$\", \"[?&]q=\"]\n",
    )
    .unwrap();
    let mut merged = a.compile_policy().unwrap();
    merged.merge_from(&b.compile_policy().unwrap());
    assert_eq!(merged.max_navigations_per_test, Some(1));
    assert_eq!(merged.disallowed_navigation_targets.len(), 2);
}

pub(super) fn run_flow_fixture(
    root: &Path,
    config: &NoMistakesConfig,
) -> (
    Vec<crate::codebase::rules::RuleFinding>,
    Vec<(Option<String>, String)>,
) {
    use crate::codebase::check_facts::{
        collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactPlan,
    };
    use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
    use crate::codebase::ts_resolver::TsConfig;
    use crate::codebase::ts_source::{facts::TsFactPlan, VisiblePathSnapshot};

    let prepared = crate::playwright::rules::prepare(root, None, config)
        .unwrap()
        .unwrap();
    let visible = VisiblePathSnapshot::new(root);
    let paths = visible.paths_for(root).to_vec();
    let session = AnalysisSession::new(None);
    session.enable_partial_checks();
    let sources = visible.source_store_for(root);
    let facts = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session,
        root,
        (paths.clone(), paths),
        CheckFactPlan {
            playwright_test_flow: true,
            graph: TsFactPlan::imports(),
            ..CheckFactPlan::default()
        },
        Some(prepared.fact_plan()),
        sources.clone(),
    );
    let tsconfig = TsConfig {
        dir: root.to_path_buf(),
        paths_dir: root.to_path_buf(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(root, &tsconfig, GraphBuildPlan::imports_and_workspace())
        .unwrap();
    let findings = check_prepared(
        root,
        config,
        &facts,
        Some(&prepared),
        Some(&graph),
        &session,
        &sources,
    )
    .unwrap();
    let incomplete = session
        .check_failures()
        .into_iter()
        .map(|f| (f.file.map(|p| p.to_string_lossy().into_owned()), f.message))
        .collect();
    (findings, incomplete)
}

#[test]
fn nav_pass_matches_main_evaluator_across_existing_fixtures() {
    let cases = [
        (
            "registration",
            "playwright-test-flow/registration",
            ".no-mistakes.yml",
        ),
        ("guards", "playwright-test-flow/guards", ".no-mistakes.yml"),
        (
            "batch_input",
            "playwright-test-flow/batch",
            ".no-mistakes.yml",
        ),
        (
            "cross_file",
            "playwright-test-flow/fixture",
            ".no-mistakes.yml",
        ),
        (
            "locator_options",
            "playwright-test-flow/locator-options",
            ".no-mistakes.yml",
        ),
        (
            "registrar_proofs",
            "playwright-test-flow/registrar-proofs",
            ".no-mistakes.yml",
        ),
        (
            "registrar_type_import",
            "playwright-test-flow/registrar-type-import",
            ".no-mistakes.yml",
        ),
    ];
    // Any extra incomplete entries allowed when nav options are enabled must be
    // listed here by (case, relative_file, message) with the reason why.
    let expected_extra_incomplete: &[(&str, &str, &str)] = &[
        // `const destination = new URL(...); await page.goto(destination.href);`
        // Dynamic URL property cannot be read when disallowedNavigationTargetPatterns is set.
        (
            "cross_file",
            "e2e/ordinary-setup.spec.ts",
            "test on line 14: could not read the Playwright navigation target at the statement on line 17",
        ),
    ];
    let mut actual_extra_incomplete: Vec<(String, String, String)> = Vec::new();

    for (name, dir, config_name) in cases {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/check-runner")
            .join(dir)
            .canonicalize()
            .unwrap();
        let mut baseline_config =
            crate::config::v2::load_v2_config(&root, Some(&root.join(config_name))).unwrap();
        baseline_config.rules.retain(|r| r.rule == super::RULE_ID);
        let (baseline_findings, baseline_incomplete) = run_flow_fixture(&root, &baseline_config);

        let mut with_opts_config = baseline_config.clone();
        for rule in &mut with_opts_config.rules {
            if rule.rule == super::RULE_ID {
                let mut map = match std::mem::replace(&mut rule.options, serde_yaml::Value::Null) {
                    serde_yaml::Value::Mapping(m) => m,
                    _ => serde_yaml::Mapping::new(),
                };
                map.insert(
                    serde_yaml::Value::String("maxNavigationsPerTest".into()),
                    serde_yaml::Value::Number(100.into()),
                );
                map.insert(
                    serde_yaml::Value::String("disallowedNavigationTargetPatterns".into()),
                    serde_yaml::Value::Sequence(vec![serde_yaml::Value::String(
                        "^/__never_matches__$".into(),
                    )]),
                );
                rule.options = serde_yaml::Value::Mapping(map);
            }
        }
        let (with_opts_findings, with_opts_incomplete) = run_flow_fixture(&root, &with_opts_config);

        assert_eq!(
            with_opts_findings, baseline_findings,
            "{name}: enabling high-limit + never-matching nav options must not add findings"
        );
        for (file, message) in with_opts_incomplete {
            if !baseline_incomplete.contains(&(file.clone(), message.clone())) {
                let rel = file
                    .as_deref()
                    .and_then(|f| Path::new(f).strip_prefix(&root).ok())
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                    .unwrap_or_else(|| file.unwrap_or_default());
                actual_extra_incomplete.push((name.to_string(), rel, message));
            }
        }
    }
    let expected: Vec<(String, String, String)> = expected_extra_incomplete
        .iter()
        .map(|(n, f, m)| ((*n).to_string(), (*f).to_string(), (*m).to_string()))
        .collect();
    assert_eq!(
        actual_extra_incomplete, expected,
        "unexpected extra incomplete entries when nav options are enabled"
    );
}

#[test]
fn uncertain_nested_blocks_always_report_incomplete_never_findings() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/nested-uncertain")
        .canonicalize()
        .unwrap();
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let (findings, incomplete) = run_flow_fixture(&root, &config);
    assert!(
        findings.is_empty(),
        "nested uncertain blocks must never emit findings: {findings:?}"
    );
    assert_eq!(
        incomplete.len(),
        72,
        "expected every one of the 72 nested uncertain tests (6x6 actions + 6x6 assertions) to report incomplete, got {}: {incomplete:?}",
        incomplete.len()
    );
}

#[test]
fn early_return_matrix_reports_incomplete_and_throw_stays_clean() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/early-return")
        .canonicalize()
        .unwrap();
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let (findings, incomplete) = run_flow_fixture(&root, &config);
    assert!(
        findings.is_empty(),
        "early return matrix must never emit findings: {findings:?}"
    );
    let mut lines: Vec<u32> = incomplete
        .iter()
        .map(|(_, msg)| {
            msg.strip_prefix("test on line ")
                .and_then(|rest| rest.split(':').next())
                .and_then(|n| n.parse().ok())
                .unwrap_or_else(|| panic!("expected `test on line N:` prefix, got: {msg}"))
        })
        .collect();
    lines.sort_unstable();
    assert_eq!(
        lines,
        vec![6, 13, 20, 29, 38, 47, 56, 68, 80, 91],
        "expected all 10 early-return tests to report incomplete and throw twins (lines 102, 109) clean, got: {incomplete:?}"
    );
}
