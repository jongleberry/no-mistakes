use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::{
    DepGraph, GraphBuildPlan, GraphFiles, PreparedGraphBuild,
};
use no_mistakes_core::codebase::test_discovery::{
    FrameworkPreparationPlan, PreparedTestProjectRequest, TestRunner,
};
use no_mistakes_core::codebase::test_filter::TestFileFilter;
use no_mistakes_core::codebase::ts_resolver::{TsConfig, TsConfigCatalog};
use no_mistakes_core::codebase::ts_source::{SourceStore, VisiblePathSnapshot};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::integration_tests::configured_runner_config_dirs_from_visible;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct ImpactGraph {
    pub(crate) sources: Arc<SourceStore>,
    pub config_warnings: Vec<no_mistakes_core::tests::Warning>,
    pub unread_markdown: Vec<crate::unread_markdown::UnreadPage>,
    pub graph: DepGraph,
    pub test_filter: TestFileFilter,
    pub vitest_projects: Vec<no_mistakes_core::integration_tests::types::ConfigProject>,
    pub jest_projects: Vec<no_mistakes_core::integration_tests::types::ConfigProject>,
    pub jest_gaps: std::collections::BTreeMap<
        (PathBuf, no_mistakes_core::integration_tests::types::JestGap),
        u32,
    >,
    pub vitest_plan_gaps: no_mistakes_core::integration_tests::runner_config::VitestPlanGaps,
    pub jest_conditional_targets: bool,
    pub cargo_discovered: Option<no_mistakes_core::codebase::test_discovery::DiscoveredTests>,
    pub vitest_discovered: no_mistakes_core::codebase::test_discovery::DiscoveredTests,
    pub jest_discovered: no_mistakes_core::codebase::test_discovery::DiscoveredTests,
    pub visible_files: no_mistakes_core::fx::PathSet,
}

mod build;
mod catalog;
mod prepare;
use catalog::catalog;
use prepare::build_test_impact_graph_for_request;

/// Test impact plus the union fact map collected for an enclosing reverse
/// query. The graph takes the broader runner catalog; the caller projects the
/// same facts through its own ordinary catalog for reverse-query fields.
pub struct PreparedImpactGraph {
    pub impact: ImpactGraph,
    facts: no_mistakes_core::codebase::ts_source::facts::TsFactMap,
}

pub struct ReverseQueryImpactRequest<'a> {
    pub root: &'a Path,
    pub tsconfig_path: Option<&'a Path>,
    pub config: &'a NoMistakesConfig,
    pub config_path: Option<&'a Path>,
    pub visible: &'a VisiblePathSnapshot,
    pub sources: &'a Arc<SourceStore>,
    pub session: &'a Arc<no_mistakes_core::codebase::analysis_session::AnalysisSession>,
    pub ordinary_graph_files: &'a GraphFiles,
}

impl PreparedImpactGraph {
    pub fn into_parts(
        self,
    ) -> (
        ImpactGraph,
        no_mistakes_core::codebase::ts_source::facts::TsFactMap,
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
    session: &'a Arc<no_mistakes_core::codebase::analysis_session::AnalysisSession>,
    include_symbols: bool,
    additional_indexable: &'a [PathBuf],
    additional_fact_plan: no_mistakes_core::codebase::ts_source::facts::TsFactPlan,
}

/// Build the canonical graph shared by the CLI and N-API impact entrypoints.
/// Discovery, source loading, runner parsing, fact collection, and graph
/// construction all consume this request's single visible snapshot.
pub fn build_test_impact_graph(
    root: &Path,
    tsconfig_path: Option<&Path>,
    config_path: Option<&Path>,
    include_symbols: bool,
) -> Result<(Arc<NoMistakesConfig>, ImpactGraph)> {
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::new(
        no_mistakes_core::diagnostics::current(),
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
pub fn build_test_impact_graph_for_reverse_query_with_prepared(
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
            no_mistakes_core::codebase::ts_source::facts::TsFactPlan::imports_and_symbols(),
    })?;
    Ok(impact)
}

fn suite_warnings(
    projects: &[no_mistakes_core::integration_tests::types::ConfigProject],
) -> impl Iterator<Item = no_mistakes_core::tests::Warning> + '_ {
    projects.iter()
        .flat_map(|project| &project.additional_suites)
        .filter_map(|suite| suite.unresolved.as_ref())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|(file, name)| no_mistakes_core::tests::Warning {
            r#type: "vitest-suite-unresolved".into(),
            file: file.clone(),
            line: None,
            message: format!("Could not resolve all test.{name} settings in {file}. Impact may miss or overselect files. Use a boolean for enabled and static arrays for include and exclude."),
        })
}

#[cfg(test)]
#[path = "impact_graph_tests.rs"]
mod tests;
