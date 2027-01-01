fn configure_scopes(
    context: (
        &no_mistakes::codebase::analysis_session::AnalysisSession,
        &Path,
    ),
    prepared: &no_mistakes::check_runner::prepared::PreparedCheckInputs,
    config: &no_mistakes::config::v2::NoMistakesConfig,
    plan: &mut no_mistakes::codebase::check_facts::CheckFactPlan,
) -> Result<()> {
    let (session, root) = context;
    if plan.integration {
        session.prepare_integration_fact_discovery(
            root,
            prepared.visible_paths.paths_for(root).as_ref(),
            config,
        );
    }
    no_mistakes::codebase::check_facts::configure_family_path_scopes(
        root,
        prepared.visible_paths.paths_for(root).as_ref(),
        config,
        prepared.visible_paths.source_store_for(root).as_ref(),
        plan,
    )?;
    (no_mistakes::codebase::postgres_analysis::hooks().configure_helper_scope)(
        root,
        config,
        &prepared.visible_paths,
        plan,
    )?;
    no_mistakes::codebase::check_facts::configure_nextjs_caching_scope(
        root,
        prepared.visible_paths.paths_for(root).as_ref(),
        config,
        &prepared.inferred_roots,
        plan,
    )
}

fn prepare_disable_directives(
    session: &no_mistakes::codebase::analysis_session::AnalysisSession,
    root: &Path,
    config: &no_mistakes::config::v2::NoMistakesConfig,
    files: &[PathBuf],
    prepared: &no_mistakes::check_runner::prepared::PreparedCheckInputs,
) -> Result<no_mistakes::codebase::rules::disable_directive_audit::PreparedDisableDirectives> {
    no_mistakes::codebase::rules::disable_directive_audit::PreparedDisableDirectives::prepare_with_deferred_duplicate_bodies(
        root,
        config,
        files,
        &prepared.visible_paths.paths_for(root),
        &prepared.visible_paths.source_store_for(root),
        Some(session),
        &prepared.test_body_selection.paths,
    )
}

fn prepare_legacy_ownerless(
    root: &Path,
    prepared: &no_mistakes::check_runner::prepared::PreparedCheckInputs,
    plan: &mut no_mistakes::codebase::check_facts::CheckFactPlan,
    graph_plan: &mut Option<no_mistakes::codebase::dependencies::graph::GraphBuildPlan>,
    graph_requires_full_file_universe: &mut bool,
) -> Result<()> {
    let sources = prepared.visible_paths.source_store_for(root);
    let baseline = no_mistakes::check_ratchet::BaselineRun::load(
        root,
        &sources,
        &prepared.visible_paths,
        prepared.config.baseline_ratchet.as_deref(),
        no_mistakes::check_ratchet::BaselineWriteMode::ReadOnly,
    )?;
    no_mistakes::check_ratchet::prepare_legacy_ownerless_plan(
        root,
        &prepared.config,
        baseline.as_ref(),
        plan,
        graph_plan,
        graph_requires_full_file_universe,
    )
}

fn merge_check_graph_plan(
    traversal: &mut no_mistakes::codebase::dependencies::SharedTraversalContext,
    check: Option<&SharedCheckContext>,
) {
    if let Some(plan) = check.and_then(SharedCheckContext::graph_plan) {
        let mut merged = traversal.build_plan();
        merged.include(plan);
        traversal.use_graph_build_plan(merged);
    }
}

/// The graph the check needs when the traversal graph covers other files.
fn build_check_graph_if_needed(
    context: &SharedCheckContext,
    facts: &no_mistakes::codebase::check_facts::CheckFactMap,
    session: std::sync::Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
) -> Option<std::sync::Arc<no_mistakes::codebase::dependencies::graph::DepGraph>> {
    // These consumers run before the domain checks could build their own.
    let follows_imports = context.prepared.config.rule_configured(
        no_mistakes::codebase::rules::REACT_NO_NESTED_BUTTONS_AND_LINKS,
    ) || context.prepared.config.rule_configured(
        no_mistakes::codebase::rules::REACT_NO_SHARED_PENDING_ID,
    );
    if context.plan.legacy_ownerless_helper_paths.is_empty() && !follows_imports {
        return None;
    }
    no_mistakes::check_ratchet::build_legacy_ownerless_graph(
        no_mistakes::check_ratchet::LegacyOwnerlessGraphInputs {
            root: &context.root,
            tsconfig: &context.prepared.tsconfig,
            tsconfig_catalog: &context.prepared.tsconfig_catalog,
            plan: context.graph_plan?,
            config_path: context.config_path.as_deref(),
            facts,
            playwright: context.prepared.playwright.as_ref(),
            prepared: context.prepared_graph.as_ref()?,
        },
        session,
    )
}
