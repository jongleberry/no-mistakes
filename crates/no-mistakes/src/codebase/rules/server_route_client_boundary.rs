use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::config::InferredRoots;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::{NoMistakesConfig, RuleDef};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "server-route-client-boundary";

pub(crate) use crate::codebase::ts_source::facts::react_analysis::ServerRouteClientBoundaryFacts as FileFacts;

pub(crate) mod native {
    use super::{FileFacts, NoMistakesConfig, Path, PathBuf, SourceStore};
    use std::collections::BTreeSet;

    pub(crate) fn configured_native_paths(
        root: &Path,
        config: &NoMistakesConfig,
        files: &[PathBuf],
        sources: Option<&SourceStore>,
    ) -> BTreeSet<PathBuf> {
        (super::super::rule_set::graph_policy()
            .boundary
            .server_route_configured_native_paths)(root, config, files, sources)
    }

    pub(crate) fn extract_native(path: &Path, source: &str) -> (FileFacts, Option<String>) {
        (super::super::rule_set::graph_policy()
            .boundary
            .server_route_extract_native)(path, source)
    }
}

pub(crate) fn validate_rule(rule: &RuleDef) -> Result<()> {
    (super::rule_set::graph_policy()
        .boundary
        .server_route_validate)(rule)
}

pub(crate) fn extract_program(
    path: &Path,
    source: &str,
    program: &oxc_ast::ast::Program<'_>,
    scope: Option<crate::codebase::ts_source::facts::react_analysis::BoundaryScope<'_>>,
) -> FileFacts {
    (super::rule_set::graph_policy()
        .boundary
        .server_route_extract_program)(path, source, program, scope)
}

pub(crate) fn uses_csharp_projects(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> bool {
    (super::rule_set::graph_policy()
        .boundary
        .server_route_uses_csharp_projects)(root, config, files)
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    (super::rule_set::graph_policy()
        .boundary
        .server_route_check)(root, config)
}

pub(crate) fn diagnostics_with_facts_for_aggregate_and_session(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    sources: &SourceStore,
    inferred_roots: Option<&InferredRoots>,
    defer_suppression: bool,
    session: Option<&AnalysisSession>,
) -> Result<AnalysisDiagnostics> {
    (super::rule_set::graph_policy()
        .boundary
        .server_route_diagnostics)(
        root,
        config,
        shared,
        sources,
        inferred_roots,
        defer_suppression,
        session,
    )
}
