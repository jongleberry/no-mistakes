use super::shared::{application_scope, union_allowed_set};
use super::*;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, NodeId};

use std::path::{Path, PathBuf};

mod directory_roots;
mod shared_facts;

/// The findings of one application, without what `unanalyzable` only advises.
fn check_rule_application(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
    opts: &Options,
    graph: &DepGraph,
    scope: shared::ApplicationScope<'_>,
) -> Result<(
    Vec<RuleFinding>,
    Vec<no_mistakes_core::codebase::dotnet::DotnetSolutionDiagnostic>,
)> {
    let (diagnostics, dotnet) =
        application::application_diagnostics(root, config, rule, opts, graph, scope)?;
    Ok((diagnostics.findings, dotnet))
}

fn fixture(name: &str) -> PathBuf {
    no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis")
            .join(name)
            .join("fixture"),
    )
}

fn resolve_tsconfig(
    root: &Path,
    explicit: Option<&Path>,
) -> Result<no_mistakes_core::codebase::ts_resolver::TsConfig> {
    no_mistakes_core::codebase::ts_resolver::resolve_tsconfig(explicit, root)
}

fn check_application(root: &Path, opts: &Options, graph: &DepGraph) -> Result<Vec<RuleFinding>> {
    let config = NoMistakesConfig {
        rules: vec![no_mistakes_core::config::v2::schema::RuleDef {
            rule: RULE_ID.to_string(),
            scope: Some(no_mistakes_core::config::v2::schema::RuleScope::Repository),
            ..Default::default()
        }],
        ..Default::default()
    };
    Ok(check_rule_application(
        root,
        &config,
        &config.rules[0],
        opts,
        graph,
        application_scope(None, None, None),
    )?
    .0)
}

fn check_with_facts(
    root: &Path,
    config: &NoMistakesConfig,
    config_path: Option<&Path>,
    tsconfig_path: Option<&Path>,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let tsconfig = resolve_tsconfig(root, tsconfig_path)?;
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::new(
        no_mistakes_core::diagnostics::current(),
    );
    shared_facts::check_with_prepared_facts_and_session(
        root,
        config,
        config_path,
        &tsconfig,
        shared,
        None,
        &session,
    )
}

#[test]
fn missing_forbidden_list_emits_config_error() {
    crate::tests::ensure_installed();
    let root = fixture("forbidden-dependencies-invalid");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let findings = check(&root, &config, None).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(findings[0]
        .message
        .contains("forbiddenModules or forbiddenFiles"));
}

#[test]
fn invalid_glob_pattern_emits_config_finding() {
    crate::tests::ensure_installed();
    let root = fixture("forbidden-dependencies-basic");
    let opts = Options {
        roots: vec!["entrypoints/api.mts".to_string()],
        forbidden_modules: vec!["[invalid".to_string()],
        forbidden_files: vec![],
        relationships: vec![],
        ..Default::default()
    };
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = no_mistakes_core::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &tsconfig,
        no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan::imports_and_workspace(),
    )
    .unwrap();
    let findings = check_application(&root, &opts, &graph).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(
        findings[0].message.contains("invalid glob pattern"),
        "message should mention invalid glob pattern: {}",
        findings[0].message
    );
}

#[test]
fn invalid_glob_pattern_in_forbidden_files_emits_config_finding() {
    crate::tests::ensure_installed();
    let root = fixture("forbidden-dependencies-basic");
    let opts = Options {
        roots: vec!["entrypoints/api.mts".to_string()],
        forbidden_modules: vec![],
        forbidden_files: vec!["[invalid".to_string()],
        relationships: vec![],
        ..Default::default()
    };
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = no_mistakes_core::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &tsconfig,
        no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan::imports_and_workspace(),
    )
    .unwrap();
    let findings = check_application(&root, &opts, &graph).unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].file, ".no-mistakes.yml");
    assert!(
        findings[0].message.contains("invalid glob pattern"),
        "message should mention invalid glob pattern: {}",
        findings[0].message
    );
}

#[test]
fn nonexistent_root_is_silently_skipped() {
    crate::tests::ensure_installed();
    let root = fixture("forbidden-dependencies-basic");
    let opts = Options {
        roots: vec!["entrypoints/does-not-exist.mts".to_string()],
        forbidden_modules: vec!["sharp".to_string()],
        forbidden_files: vec![],
        relationships: vec![],
        ..Default::default()
    };
    let tsconfig = no_mistakes_core::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths: vec![],
        paths_dir: root.clone(),
        base_url: None,
    };
    let graph = no_mistakes_core::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &tsconfig,
        no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan::imports_and_workspace(),
    )
    .unwrap();
    let findings = check_application(&root, &opts, &graph).unwrap();
    assert!(
        findings.is_empty(),
        "nonexistent root should produce no findings"
    );
}

#[test]
fn queue_job_nodes_are_not_matched() {
    crate::tests::ensure_installed();
    use no_mistakes_core::codebase::dependencies::graph::from_typed_maps;
    use no_mistakes_core::codebase::dependencies::{EdgeKind, NodeId};
    let root = fixture("forbidden-dependencies-basic");
    let root_file =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&root.join("entrypoints/api.mts"));
    let queue_file =
        no_mistakes_core::codebase::ts_resolver::normalize_path(&root.join("jobs/queue.mts"));
    let root_node = NodeId::file(root_file.clone());
    let queue_node = NodeId::queue_job(queue_file.clone(), "process");
    let forward = [(
        root_node.clone(),
        vec![(queue_node.clone(), EdgeKind::QueueEnqueue)],
    )]
    .into_iter()
    .collect();
    let reverse = [(
        queue_node.clone(),
        vec![(root_node.clone(), EdgeKind::QueueEnqueue)],
    )]
    .into_iter()
    .collect();
    let graph = from_typed_maps(root.clone(), forward, reverse);
    let opts = Options {
        roots: vec!["entrypoints/api.mts".to_string()],
        forbidden_modules: vec!["*".to_string()],
        forbidden_files: vec!["**".to_string()],
        relationships: vec![],
        ..Default::default()
    };
    let findings = check_application(&root, &opts, &graph).unwrap();
    assert!(findings.is_empty(), "QueueJob nodes should not be matched");
}

#[test]
fn no_rule_configured_returns_empty() {
    crate::tests::ensure_installed();
    let root = fixture("forbidden-dependencies-basic");
    let raw = "rules: []";
    let cfg: no_mistakes_core::config::v2::NoMistakesConfig = serde_yaml::from_str(raw).unwrap();
    let findings = check(&root, &cfg, None).unwrap();
    assert!(
        findings.is_empty(),
        "should return empty when rule not configured"
    );
}

#[test]
fn explicit_tsconfig_path_is_used() {
    crate::tests::ensure_installed();
    let root = fixture("forbidden-dependencies-basic");
    let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
    let tsconfig_path = root.join("tsconfig.json");
    let findings = check(&root, &config, Some(&tsconfig_path)).unwrap();
    assert_eq!(
        findings.len(),
        1,
        "should still find the violation with explicit tsconfig"
    );
}

#[test]
fn absolute_root_path_resolves() {
    crate::tests::ensure_installed();
    let root = fixture("forbidden-dependencies-basic");
    let abs_root = root.join("entrypoints/api.mts");
    let opts = Options {
        roots: vec![abs_root.to_string_lossy().to_string()],
        forbidden_modules: vec!["sharp".to_string()],
        forbidden_files: vec![],
        relationships: vec![],
        ..Default::default()
    };
    let tsconfig = resolve_tsconfig(&root, None).unwrap();
    let graph = no_mistakes_core::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &tsconfig,
        no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan::imports_and_workspace(),
    )
    .unwrap();
    let findings = check_application(&root, &opts, &graph).unwrap();
    assert_eq!(
        findings.len(),
        1,
        "absolute path root should produce the same finding"
    );
    assert_eq!(
        findings[0].file, "entrypoints/api.mts",
        "file should be repo-relative even when root is absolute"
    );
}

mod config_path;
mod globs;
mod prepared_support;

mod allowance_audit;

#[test]
fn import_forms_default_and_type_imports_match_across_standalone_and_shared_facts() {
    crate::tests::ensure_installed();
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/forbidden-dependencies/fixture");
    for name in ["import-forms-default", "import-forms-type-imports"] {
        let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&base.join(name));
        let config = no_mistakes_core::config::v2::load_v2_config(&root, None).unwrap();
        let graph_plan = graph_plan(&config).expect("forbidden-dependencies plan");
        let (fact_plan, fact_context) =
            no_mistakes_core::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan(
                &root, graph_plan,
            );
        let files = no_mistakes_core::codebase::ts_source::discover_files(
            &root,
            &config.filesystem.skip_directories,
        );
        let shared = no_mistakes_core::codebase::check_facts::collect_check_facts(
            &root,
            files,
            no_mistakes_core::codebase::check_facts::CheckFactPlan {
                graph: fact_plan,
                graph_context: fact_context,
                ..Default::default()
            },
        );
        let standalone = check(&root, &config, None).unwrap();
        let with_facts = check_with_facts(&root, &config, None, None, &shared).unwrap();
        assert_eq!(with_facts, standalone, "parity mismatch on {name}");
        assert!(
            standalone
                .iter()
                .all(|finding| !finding.file.contains("clean")),
            "clean twins must stay quiet in {name}: {standalone:?}"
        );
    }
}

#[test]
fn workspace_and_import_type_relationships_default_on_and_respect_false_opt_out() {
    crate::tests::ensure_installed();
    use no_mistakes_core::codebase::dependencies::RelationshipArg;
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/forbidden-dependencies/fixture/import-forms-default"),
    );
    let tsconfig = resolve_tsconfig(&root, None).unwrap();
    let graph = no_mistakes_core::codebase::dependencies::graph::DepGraph::build_with_plan(
        &root,
        &tsconfig,
        no_mistakes_core::codebase::dependencies::graph::GraphBuildPlan::imports_and_workspace(),
    )
    .unwrap();
    let default_opts = Options {
        roots: vec!["src/workspace-type/violator.mts".to_string()],
        forbidden_modules: vec!["node:worker_threads".to_string()],
        forbidden_files: vec![
            "**/listener".to_string(),
            "packages/forbidden-ws/**".to_string(),
        ],
        relationships: vec![RelationshipArg::Workspace, RelationshipArg::ImportType],
        ..Default::default()
    };
    let findings = check_application(&root, &default_opts, &graph).unwrap();
    let mut summary: Vec<(Option<&str>, Option<&str>)> = findings
        .iter()
        .map(|f| (f.target.as_deref(), f.import.as_deref()))
        .collect();
    summary.sort();
    assert_eq!(
        summary,
        vec![
            (
                Some("packages/forbidden-ws/src/index.mts"),
                Some("workspace-type-import")
            ),
            (Some("src/missing/listener"), Some("type-import")),
            (Some("worker_threads"), Some("type-import")),
        ]
    );

    let opted_out = Options {
        include_type_imports: false,
        ..default_opts
    };
    let opted_out_findings = check_application(&root, &opted_out, &graph).unwrap();
    assert!(
        opted_out_findings.is_empty(),
        "includeTypeImports: false must silence type-only graph and supplemental findings: {opted_out_findings:?}"
    );
}
