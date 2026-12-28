use super::*;

#[test]
fn prebuilt_snapshot_catalog_entrypoint_accepts_an_empty_catalog() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check-runner/empty");
    let config = crate::config::v2::NoMistakesConfig::default();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &[]);

    let findings = run_filesystem_rules_with_config_snapshot_and_vitest_catalog(
        &root,
        &config,
        &[],
        &snapshot,
        None,
    )
    .unwrap();

    assert!(findings.is_empty());
}

#[test]
fn pre_discovered_entrypoints_do_not_start_another_discovery_snapshot() {
    let entrypoints = include_str!("../entrypoints.rs");
    assert_eq!(
        entrypoints.matches("VisiblePathSnapshot::new(").count(),
        1,
        "only the standalone entrypoint may discover paths"
    );
}

#[test]
fn supplied_workflow_policy_requires_the_prepared_topology() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-local-action-checkout/fixture/unit");
    let files = [root.join(".github/workflows/order.yml")];
    let config: crate::config::v2::NoMistakesConfig =
        serde_yaml::from_str("rules:\n  - rule: workflow-topology-policy\n    scope: repository\n")
            .unwrap();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::from_paths(&root, &files);
    let error = run_filesystem_rules_with_config_snapshot_catalog_and_sources(
        &root,
        &config,
        &files,
        PreparedFilesystemRuleInputs {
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
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("prepared workflow documents are required for workflow-topology-policy"),
        "{error:#}"
    );
}

#[test]
fn supplied_config_rejects_malformed_discovery_roots_before_source_analysis() {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/check-runner/empty");
    let config: crate::config::v2::NoMistakesConfig = serde_yaml::from_str(
        "rules:\n  - rule: rust-max-lines-per-file\n    scope: repository\n    options:\n      roots: 42\n",
    ).unwrap();
    let error = run_filesystem_rules_with_config(&root, &config, &[root.join(".no-mistakes.yml")])
        .unwrap_err();
    assert!(
        error.to_string().contains("rust-max-lines-per-file"),
        "{error:#}"
    );
    assert!(error.to_string().contains("sequence"), "{error:#}");
}

fn scenario_manifest_input(
    root: &std::path::Path,
) -> (
    crate::codebase::ts_source::VisiblePathSnapshot,
    std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    std::sync::Arc<std::vec::Vec<std::path::PathBuf>>,
    std::sync::Arc<crate::codebase::workspaces::IndexedWorkspaceMap>,
) {
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(root);
    let sources = snapshot.source_store_for(root);
    let visible = snapshot.paths_for(root);
    let workspace = std::sync::Arc::new(
        crate::codebase::workspaces::load_indexed_from_source_store(root, &sources)
            .unwrap_or_default(),
    );
    (snapshot, sources, visible, workspace)
}

#[test]
fn redirect_only_prepared_resolver_rejects_manifest_sql_facts() {
    let source = crate::test_support::rule_fixture_root("postgres-sql-statement-policy")
        .join("scenario-manifest");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path();
    let config_path = root.join("spread.yml");
    let config = crate::config::v2::load_v2_config(root, Some(&config_path)).unwrap();
    let files = vec![root.join("known.ts")];
    let (snapshot, sources, visible, _workspace) = scenario_manifest_input(root);
    let facts =
        super::super::entrypoints::prepare_call_site_facts(root, &config, &files, &sources, None)
            .unwrap()
            .unwrap();
    let catalog = crate::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources(
        root,
        &[root.to_path_buf()],
        visible.as_ref(),
        sources.as_ref(),
    );
    let session = crate::codebase::analysis_session::AnalysisSession::new(None);
    let redirect_only =
        crate::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver::new(
            &catalog,
            &files,
            session.as_ref(),
        );

    let error = run_filesystem_rules_with_config_snapshot_catalog_sources_and_facts(
        root,
        &config,
        &files,
        PreparedFilesystemRuleInputs {
            dependency_graph: None,
            session: None,
            snapshot: &snapshot,
            next_config_resolver: Some(&redirect_only),
            vitest_catalog: None,
            sources,
            workflow_documents: None,
            tsconfig_gate_project_inputs: None,
            config_path: Some(&config_path),
        },
        Some(&facts),
    )
    .unwrap_err();

    assert!(
        error
            .to_string()
            .contains("manifest-capable prepared resolver"),
        "{error:#}"
    );
}

#[test]
fn manifest_capable_resolver_uses_snapshot_when_discovery_is_empty() {
    use crate::codebase::ts_resolver::ImportResolverFacade;

    let source = crate::test_support::rule_fixture_root("postgres-sql-statement-policy")
        .join("scenario-manifest");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path();
    let config_path = root.join("spread-chain.yml");
    let config = crate::config::v2::load_v2_config(root, Some(&config_path)).unwrap();
    let files: Vec<std::path::PathBuf> = Vec::new();
    let (_snapshot, sources, visible, workspace) = scenario_manifest_input(root);
    let catalog =
        crate::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources_with_workspace(
            root,
            &[root.to_path_buf()],
            visible.as_ref(),
            sources.as_ref(),
            &workspace,
        );
    let session = crate::codebase::analysis_session::AnalysisSession::new(None);
    let resolver =
        crate::codebase::rules::nextjs_redirect_destinations::PreparedConfigResolver::for_request(
            None,
            &catalog,
            &files,
            session.as_ref(),
            &config,
            || (visible, workspace),
        )
        .expect("scenario manifests require a prepared resolver");
    let scope = resolver
        .imports()
        .expect("resolver must be manifest-capable");

    assert_eq!(
        scope.resolve("./spread-mid.mts", &root.join("spread-domain.mts")),
        Some(root.join("spread-mid.mts"))
    );
}

#[test]
fn empty_discovery_preserves_sibling_manifest_visibility() {
    let source = crate::test_support::rule_fixture_root("postgres-sql-statement-policy")
        .join("scenario-manifest");
    let fixture = crate::test_support::materialize_saved_fixture(&source);
    let root = fixture.path().join("project/app");
    let config_path = root.join("sibling.yml");
    let config = crate::config::v2::load_v2_config(&root, Some(&config_path)).unwrap();
    let files: Vec<std::path::PathBuf> = Vec::new();
    let snapshot = crate::codebase::ts_source::VisiblePathSnapshot::new(&root);

    let findings = run_filesystem_rules_with_config_snapshot_catalog_and_sources(
        &root,
        &config,
        &files,
        PreparedFilesystemRuleInputs {
            dependency_graph: None,
            session: None,
            snapshot: &snapshot,
            next_config_resolver: None,
            vitest_catalog: None,
            sources: snapshot.source_store_for(&root),
            workflow_documents: None,
            tsconfig_gate_project_inputs: None,
            config_path: Some(&config_path),
        },
    )
    .unwrap();

    assert!(findings.is_empty(), "{findings:#?}");
}
