use no_mistakes_core::check_runner::run_all_with_evidence;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::check_facts::{collect_check_facts, CheckFactMap, CheckFactPlan};
use no_mistakes_core::codebase::dependencies::graph::{
    from_raw_maps, ts_fact_plan_and_context_for_plan,
    ts_fact_plan_and_context_for_plan_with_config, DepGraph, GraphBuildPlan,
};
use no_mistakes_core::codebase::rules::host::GraphRuleRequest;
use no_mistakes_core::codebase::rules::{
    forbidden_dependencies, run_check, run_check_with_facts, run_filesystem_rules,
    try_canonical_graph_plan, FORBIDDEN_CALLS, FORBIDDEN_DEPENDENCIES, FORBIDDEN_WORKSPACE_CLOSURE,
};
use no_mistakes_core::codebase::ts_resolver::{normalize_path, TsConfig};
use no_mistakes_core::codebase::ts_source::discover_files;
use no_mistakes_core::config::v2::load_v2_config;
use no_mistakes_core::config::v2::schema::{RuleDef, RuleScope};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::diagnostics::{InvocationGuard, InvocationObserver};
use no_mistakes_core::test_support::materialize_saved_fixture;
use no_mistakes_core::test_support::registered::graph_rule_findings_for_test;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn fixture(name: &str) -> PathBuf {
    normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases")
            .join(name)
            .join("fixture"),
    )
}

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

fn error_from(config: &NoMistakesConfig) -> anyhow::Error {
    let root = Path::new("/repo");
    let shared = CheckFactMap::default();
    let graph = from_raw_maps(root.to_path_buf(), HashMap::new(), HashMap::new());
    let mut request = GraphRuleRequest::for_test(root, config, &shared, None);
    request.dependency_graph = Some(&graph);
    graph_rule_findings_for_test(request, None)
        .err()
        .expect("invalid graph rule must fail")
}

#[test]
fn run_all_keeps_forbidden_graph_files_outside_filesystem_skips() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/forbidden-deps-ignores-filesystem-skip/fixture");
    let config = root.join(".no-mistakes.yml");
    let results = run_all_with_evidence(root, Some(config), None, false, false).unwrap();
    assert!(results
        .rules
        .iter()
        .any(|f| f.rule == FORBIDDEN_DEPENDENCIES));
}

#[test]
fn run_all_skips_discovery_for_forbidden_deps_only() {
    let root = fixture("codebase-analysis/forbidden-dependencies-basic");
    let config = root.join(".no-mistakes.yml");
    let results = run_all_with_evidence(root, Some(config), None, false, false).unwrap();
    assert!(results
        .rules
        .iter()
        .any(|f| f.rule == FORBIDDEN_DEPENDENCIES));
}

#[test]
fn lint_suppressions_and_call_graph_share_one_ast_parse() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/forbidden-lint-suppressions/fixture/shared");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().canonicalize().unwrap();
    let observer = InvocationObserver::new(true);
    let result = {
        let _guard = InvocationGuard::install(Arc::clone(&observer));
        run_all_with_evidence(root, None, None, false, false).unwrap()
    };
    assert!(result
        .rules
        .iter()
        .any(|f| f.rule == "forbidden-lint-suppressions"));
    assert!(result.rules.iter().any(|f| f.rule == "forbidden-calls"));
    let work = observer.snapshot().work;
    assert_eq!(work.get("parse.files"), Some(&1), "{work:#?}");
    assert_eq!(work.get("parse.files_after_extract"), Some(&1), "{work:#?}");
}

#[test]
fn forbidden_workspace_closure_preserves_repo_workspace_for_project_rules() {
    let root = normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../test-cases/rules/filesystem-dispatch/forbidden-workspace-project-root/fixture",
    ));
    let config = root.join(".no-mistakes.yml");
    let findings = run_filesystem_rules(&root, Some(&config)).unwrap();
    assert_eq!(findings.len(), 1, "{findings:#?}");
    assert_eq!(findings[0].rule, FORBIDDEN_WORKSPACE_CLOSURE);
    assert_eq!(findings[0].file, "packages/domain/package.json");
    assert_eq!(
        findings[0].import.as_deref(),
        Some("@acme/app -> @acme/domain -> @acme/secret")
    );
}

#[test]
fn forbidden_selectors_preserve_existing_literal_bracket_files_and_directories() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/forbidden-dependencies-globs/fixture"),
    );
    let path = root.join("literal-roots.yml");
    let mut findings = run_filesystem_rules(&root, Some(&path)).unwrap();
    findings.extend(run_check(&root, Some(&path), None).unwrap());
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].rule, "unused-allow-entry");
    assert_eq!(findings[0].target.as_deref(), Some("shared/testing/**"));
}

#[test]
fn propagates_forbidden_dependencies_fact_errors() {
    let config = invalid_filter_config(
        FORBIDDEN_DEPENDENCIES,
        "roots: [entrypoints/api.mts]\nforbiddenModules: [sharp]",
    );
    let error = error_from(&config);
    assert!(
        error
            .to_string()
            .contains("shared check facts are missing graph facts"),
        "unexpected error: {error:#}"
    );
}

#[test]
fn failed_application_retains_healthy_findings_for_the_same_rule() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/check-consumer-isolation"),
    );
    let config = load_v2_config(&root, Some(&root.join("applications.yml"))).unwrap();
    let tsconfig = TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &tsconfig,
        GraphBuildPlan {
            imports: true,
            calls: true,
            mock_boundaries: true,
            ..Default::default()
        },
    )
    .unwrap();
    let shared = CheckFactMap::default();
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let mut request = GraphRuleRequest::for_test(&root, &config, &shared, None);
    request.dependency_graph = Some(&graph);
    let output = graph_rule_findings_for_test(request, Some(&session)).unwrap();
    assert_eq!(output.findings.len(), 1, "{:?}", output.findings);
    assert!(output.findings[0].file.ends_with("healthy.ts"));
    assert!(output.findings[0].message.contains("application #2"));
    assert_eq!(session.check_failures().len(), 1);
    assert!(session.check_failures()[0].message.contains("broken.ts"));
}

#[test]
fn ordinary_graph_dispatch_propagates_owned_configuration_errors() {
    for (consumer, options, expected) in [
        (
            FORBIDDEN_CALLS,
            "{}",
            "requires at least one options.roots selector",
        ),
        (
            "production-exports-only-used-by-tests",
            "productionRoots: [src]\ntestGlobs: ['**/*.test.ts']",
            "include contains invalid glob",
        ),
    ] {
        let error = error_from(&invalid_filter_config(consumer, options));
        assert!(
            error.to_string().contains(expected),
            "{consumer}: {error:#}"
        );
    }
}

#[test]
fn run_check_with_facts_uses_the_caller_tsconfig_universe() {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check/prepared-facts-tsconfig-universe");
    let fixture = materialize_saved_fixture(&source);
    let root = fixture.path().to_path_buf();
    let generated_tsconfig = root.join("packages/app/tsconfig.json");
    let mut caller_files = discover_files(&root, &[]);
    assert!(!caller_files.contains(&generated_tsconfig));
    caller_files.push(generated_tsconfig);
    caller_files.sort();
    let config = load_v2_config(&root, None).unwrap();
    let graph_plan = try_canonical_graph_plan(&config).unwrap().unwrap();
    let (graph, graph_context) =
        ts_fact_plan_and_context_for_plan_with_config(&root, graph_plan, None);
    let facts = collect_check_facts(
        &root,
        caller_files,
        CheckFactPlan {
            imports: true,
            graph,
            graph_context,
            ..Default::default()
        },
    );
    let findings = run_check_with_facts(&root, None, None, &facts).unwrap();
    assert!(findings.iter().any(|finding| {
        finding.rule == FORBIDDEN_DEPENDENCIES
            && finding.file == "packages/app/src/api.ts"
            && finding.target.as_deref() == Some("sharp")
    }));
}

#[test]
fn run_check_executes_forbidden_dependencies_rule() {
    let root = fixture("codebase-analysis/forbidden-dependencies-basic");
    let findings = run_check(&root, None, None).unwrap();
    assert!(findings.iter().any(|f| f.rule == FORBIDDEN_DEPENDENCIES));
}

#[test]
fn prepared_run_check_matches_the_individual_forbidden_dependency_api() {
    let root = fixture("codebase-analysis/forbidden-dependencies-basic");
    let config = load_v2_config(&root, None).unwrap();
    let tsconfig = root.join("tsconfig.json");
    let prepared = run_check(&root, None, Some(&tsconfig))
        .unwrap()
        .into_iter()
        .filter(|finding| finding.rule == FORBIDDEN_DEPENDENCIES)
        .collect::<Vec<_>>();
    let individual =
        forbidden_dependencies::check_with_config(&root, &config, None, Some(&tsconfig)).unwrap();
    assert_eq!(prepared, individual);
    assert!(!prepared.is_empty());
}

#[test]
fn run_check_with_facts_executes_forbidden_dependencies_rule() {
    let root = fixture("codebase-analysis/forbidden-dependencies-basic");
    let tsconfig = root.join("tsconfig.json");
    let config = load_v2_config(&root, None).unwrap();
    let graph_plan = forbidden_dependencies::graph_plan(&config).unwrap();
    let (graph, graph_context) = ts_fact_plan_and_context_for_plan(&root, graph_plan);
    let shared = collect_check_facts(
        &root,
        discover_files(&root, &[]),
        CheckFactPlan {
            graph,
            graph_context,
            ..Default::default()
        },
    );
    let findings = run_check_with_facts(&root, None, Some(&tsconfig), &shared).unwrap();
    assert!(findings.iter().any(|f| f.rule == FORBIDDEN_DEPENDENCIES));
}

#[test]
fn run_check_with_facts_executes_forbidden_calls_with_prepared_vitest_catalog() {
    let root = normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-calls/coverage/fixture"),
    );
    let config_path = root.join(".no-mistakes.yml");
    let config = load_v2_config(&root, Some(&config_path)).unwrap();
    let graph_plan = try_canonical_graph_plan(&config)
        .unwrap()
        .expect("forbidden-calls requires a graph");
    assert!(graph_plan.calls);
    let (graph, graph_context) = ts_fact_plan_and_context_for_plan(&root, graph_plan);
    let shared = collect_check_facts(
        &root,
        discover_files(&root, &[]),
        CheckFactPlan {
            graph,
            graph_context,
            ..Default::default()
        },
    );
    let findings = run_check_with_facts(&root, Some(&config_path), None, &shared).unwrap();
    assert!(findings.iter().any(|finding| {
        finding.rule == FORBIDDEN_CALLS
            && finding.file == "src/entry.mts"
            && finding.target.as_deref() == Some("global `setTimeout`")
    }));
}

#[test]
fn run_check_with_facts_reports_missing_forbidden_dependency_graph_facts() {
    let root = fixture("codebase-analysis/forbidden-dependencies-basic");
    let shared = CheckFactMap::default();
    let error = run_check_with_facts(&root, None, None, &shared).unwrap_err();
    assert!(format!("{error:#}").contains("missing graph facts"));
}
