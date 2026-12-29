use anyhow::Result;
use no_mistakes::codebase::dependencies::graph::{
    DepGraph, GraphBuildPlan, GraphFiles, PreparedGraphBuild,
};
use no_mistakes::codebase::test_discovery::{
    DiscoveredTests, FrameworkPreparationPlan, PreparedTestProjectRequest, TestRunner,
};
use no_mistakes::codebase::test_filter::TestFileFilter;
use no_mistakes::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use no_mistakes::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes::config::v2::NoMistakesConfig;
use no_mistakes::integration_tests::configured_runner_config_dirs_from_visible;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod build;
mod catalog;
mod prepare;
use catalog::catalog;
use prepare::build_test_impact_graph_for_request;

pub(crate) struct ImpactGraph {
    pub(crate) config_warnings: Vec<super::Warning>,
    pub(crate) unread_markdown: Vec<super::unread_markdown::UnreadPage>,
    pub(crate) graph: DepGraph,
    pub(crate) test_filter: TestFileFilter,
    pub(crate) vitest_projects: Vec<no_mistakes::integration_tests::types::ConfigProject>,
    pub(crate) jest_projects: Vec<no_mistakes::integration_tests::types::ConfigProject>,
    pub(crate) jest_gaps:
        std::collections::BTreeMap<(PathBuf, no_mistakes::integration_tests::types::JestGap), u32>,
    pub(crate) vitest_plan_gaps: no_mistakes::integration_tests::runner_config::VitestPlanGaps,
    pub(crate) cargo_discovered: Option<DiscoveredTests>,
    pub(crate) vitest_discovered: DiscoveredTests,
    pub(crate) jest_discovered: DiscoveredTests,
    pub(crate) visible_files: crate::fx::PathSet,
}

/// Test impact plus the union fact map collected for an enclosing reverse
/// query. The graph takes the broader runner catalog; the caller projects the
/// same facts through its own ordinary catalog for reverse-query fields.
pub(crate) struct PreparedImpactGraph {
    pub(crate) impact: ImpactGraph,
    facts: no_mistakes::codebase::ts_source::facts::TsFactMap,
}

pub(crate) struct ReverseQueryImpactRequest<'a> {
    pub(crate) root: &'a Path,
    pub(crate) tsconfig_path: Option<&'a Path>,
    pub(crate) config: &'a NoMistakesConfig,
    pub(crate) config_path: Option<&'a Path>,
    pub(crate) visible: &'a VisiblePathSnapshot,
    pub(crate) sources: &'a Arc<SourceStore>,
    pub(crate) session: &'a Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
    pub(crate) ordinary_graph_files: &'a GraphFiles,
}

impl PreparedImpactGraph {
    pub(crate) fn into_parts(
        self,
    ) -> (
        ImpactGraph,
        no_mistakes::codebase::ts_source::facts::TsFactMap,
    ) {
        (self.impact, self.facts)
    }
}

#[derive(Clone, Copy)]
struct PreparedImpactGraphRequest<'a> {
    root: &'a Path,
    tsconfig_path: Option<&'a Path>,
    config: &'a NoMistakesConfig,
    config_path: Option<&'a Path>,
    visible: &'a VisiblePathSnapshot,
    sources: &'a Arc<SourceStore>,
    session: &'a Arc<no_mistakes::codebase::analysis_session::AnalysisSession>,
    include_symbols: bool,
    additional_indexable: &'a [PathBuf],
    additional_fact_plan: no_mistakes::codebase::ts_source::facts::TsFactPlan,
}

/// Build the canonical graph shared by the CLI and N-API impact entrypoints.
/// Discovery, source loading, runner parsing, fact collection, and graph
/// construction all consume this request's single visible snapshot.
pub(crate) fn build_test_impact_graph(
    root: &Path,
    tsconfig_path: Option<&Path>,
    config_path: Option<&Path>,
    include_symbols: bool,
) -> Result<(Arc<NoMistakesConfig>, ImpactGraph)> {
    let session = no_mistakes::codebase::analysis_session::AnalysisSession::new(
        crate::diagnostics::current(),
    );
    // Impact needs imports even through files excluded from ordinary source reads.
    let dataset = session.dataset(root);
    let config = dataset.source_config(config_path)?;
    let visible = session.visible_paths(root);
    let sources = dataset.sources_for(root);
    let prepared = build_test_impact_graph_for_request(PreparedImpactGraphRequest {
        root,
        tsconfig_path,
        config: &config,
        config_path,
        visible: &visible,
        sources: &sources,
        session: &session,
        include_symbols,
        additional_indexable: &[],
        additional_fact_plan: Default::default(),
    })?;
    Ok((config, prepared.impact))
}

/// Build test impact and the union TS facts needed by an enclosing reverse
/// query. The caller must project the returned facts through its ordinary
/// catalog; the broader runner catalog below remains test-impact-only.
pub(crate) fn build_test_impact_graph_for_reverse_query_with_prepared(
    request: ReverseQueryImpactRequest<'_>,
) -> Result<PreparedImpactGraph> {
    let ReverseQueryImpactRequest {
        root,
        tsconfig_path,
        config,
        config_path,
        visible,
        sources,
        session,
        ordinary_graph_files,
    } = request;
    let impact = build_test_impact_graph_for_request(PreparedImpactGraphRequest {
        root,
        tsconfig_path,
        config,
        config_path,
        visible,
        sources,
        session,
        include_symbols: false,
        additional_indexable: ordinary_graph_files.indexable(),
        additional_fact_plan:
            no_mistakes::codebase::ts_source::facts::TsFactPlan::imports_and_symbols(),
    })?;
    Ok(impact)
}

fn suite_warnings(
    projects: &[no_mistakes::integration_tests::types::ConfigProject],
) -> impl Iterator<Item = super::Warning> + '_ {
    projects.iter()
        .flat_map(|project| &project.additional_suites)
        .filter_map(|suite| suite.unresolved.as_ref())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|(file, name)| super::Warning {
            r#type: "vitest-suite-unresolved".into(),
            file: file.clone(),
            line: None,
            message: format!("Could not resolve all test.{name} settings in {file}. Impact may miss or overselect files. Use a boolean for enabled and static arrays for include and exclude."),
        })
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[path = "impact_graph_tests.rs"]
mod tests;
