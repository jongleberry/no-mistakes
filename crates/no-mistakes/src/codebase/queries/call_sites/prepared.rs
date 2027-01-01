use super::super::shared::{ReversePrepared, Target};
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan, PreparedGraphBuild};
use crate::codebase::ts_source::facts::TsFactPlan;

pub(super) struct CallSitesAnalysis {
    pub(super) facts: crate::codebase::ts_source::facts::TsFactMap,
    pub(super) graph: DepGraph,
    pub(super) files: crate::codebase::dependencies::graph::GraphFiles,
    pub(super) diagnostics: std::sync::Arc<super::QueryDiagnostics>,
}

pub(super) fn prepare(target: &Target) -> anyhow::Result<CallSitesAnalysis> {
    let mut prepared = target.prepare_call_sites_base()?;
    prepared.graph_files.add_explicit_root(&target.abs_file);
    let (facts, omitted_build_output_imports) =
        super::super::reverse::collect_prepared_reverse_facts(target, &mut prepared, fact_plan())?;
    let graph = build_graph(
        target,
        &prepared.graph_files,
        &prepared.tsconfig_catalog,
        prepared.workspace.clone(),
        &facts,
    )?;
    let mut shared = shared_diagnostics(
        target,
        &prepared.graph_files,
        &facts,
        &prepared.tsconfig_catalog,
    );
    shared.record_build_output_imports_skipped(omitted_build_output_imports);
    Ok(CallSitesAnalysis {
        diagnostics: for_target(&shared, target, &prepared.glob_inputs(target), &facts),
        facts,
        graph,
        files: prepared.graph_files,
    })
}

/// The call facts that the query reads besides imports and symbols.
fn fact_plan() -> TsFactPlan {
    TsFactPlan {
        function_calls: true,
        symbol_references: true,
        value_flow: true,
        call_sites: true,
        ..Default::default()
    }
}

/// The gaps that every target of one file universe has in common.
fn shared_diagnostics(
    target: &Target,
    files: &crate::codebase::dependencies::graph::GraphFiles,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
) -> super::QueryDiagnostics {
    target.session.record_work("query_diagnostics.builds", 1);
    let sources = files.import_sources(Some(facts));
    let mut diagnostics =
        super::QueryDiagnostics::from_prepared(sources.as_ref(), facts, &target.root);
    super::super::reverse::record_missing_resource_gaps(
        files,
        facts,
        target,
        catalog,
        &mut diagnostics,
    );
    diagnostics
}

/// Expand component imports for an ordinary `call-sites` projection and apply
/// any new facts or unresolved workspace component gaps to `extended`.
fn expand_ordinary_components(
    owner: &Target,
    catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    files: &crate::codebase::dependencies::graph::GraphFiles,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
    extended: &mut Option<crate::codebase::ts_source::facts::TsFactMap>,
    plan: TsFactPlan,
) {
    let resolver = crate::codebase::dependencies::graph::GraphImportResolver::new(
        catalog.config_for(&owner.abs_file),
        Some(catalog),
        files,
        None,
        None,
        &owner.session,
    );
    use crate::codebase::ts_source::facts::collect::components;
    let context = crate::codebase::ts_source::facts::TsFactContext::default();
    let expansion = components::expand_missing_with_resolver(components::ExpandMissingRequest {
        seed_paths: files.indexable(),
        lookup: extended.as_ref().unwrap_or(facts),
        resolver: &resolver,
        workspace,
        visible: files,
        session: &owner.session,
        plan,
        context: &context,
        sources: &owner.sources,
    });
    if !expansion.extra.is_empty() || !expansion.gaps.is_empty() {
        let all = extended.get_or_insert_with(|| facts.clone());
        all.extend(expansion.extra);
        components::record_expansion_gaps(all, expansion.gaps);
    }
}

/// Adds the computed loads that may name this target.
fn for_target(
    shared: &super::QueryDiagnostics,
    target: &Target,
    inputs: &crate::codebase::dependencies::graph::GlobMatchInputs<'_>,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
) -> std::sync::Arc<super::QueryDiagnostics> {
    let mut diagnostics = shared.clone();
    diagnostics.record_computed_loads(inputs, facts, &target.abs_file);
    std::sync::Arc::new(diagnostics)
}

fn build_graph(
    target: &Target,
    graph_files: &crate::codebase::dependencies::graph::GraphFiles,
    catalog: &crate::codebase::ts_resolver::TsConfigCatalog,
    workspace: std::sync::Arc<crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    facts: &crate::codebase::ts_source::facts::TsFactMap,
) -> anyhow::Result<DepGraph> {
    let plan = GraphBuildPlan {
        calls: true,
        ..GraphBuildPlan::imports_and_workspace()
    };
    // Lightweight call queries do not load domain configuration.
    let config = crate::config::v2::NoMistakesConfig::default();
    let codebase_config =
        crate::codebase::config::config_from_loaded_v2(&target.root, None, &config);
    let graph_config =
        crate::codebase::dependencies::graph::prepare_graph_config_with_test_filter_and_workspace(
            &target.root,
            plan,
            &codebase_config,
            &config,
            &target.visible_paths,
            crate::codebase::testing_analysis::test_filter::TestFileFilter::fallback_only(),
            workspace,
        )?;
    let graph = DepGraph::build_with_plan_files_prepared_config_facts_resolution_cache_and_session(
        PreparedGraphBuild {
            root: &target.root,
            tsconfig: catalog.config_for(&target.abs_file),
            tsconfig_catalog: Some(catalog),
            plan,
            graph_files,
            config_path: None,
            prepared: &graph_config,
            facts: Some(facts),
            import_resolution_cache: None,
            dotnet_facts: None,
            swift_facts: None,
            swift_reverse_seeds: None,
            visible_paths: Some(&target.visible_paths),
        },
        target.session.clone(),
    )?;
    Ok(graph)
}

mod ordinary;
pub use ordinary::{OrdinaryCallSites, OrdinaryCallSitesPlan};
