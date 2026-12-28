use crate::codebase::testing_analysis::test_filter::TestFileFilter;
use crate::codebase::ts_resolver::{
    find_tsconfig_from_visible, ImportResolution, ImportResolver, ScopedImportResolver, TsConfig,
    TsConfigCatalog,
};
use crate::config::v2::ConfigView;
use crate::edge_index::{CanonicalEdge, PreparedRelationshipIndex};
use crate::server_routes::model::{FileFacts, PreparedProjectReport, ProjectReport, RouteSite};
use crate::server_routes::mounts::{prefixes_for, resolve_mounts_with_resolver};
use crate::server_routes::normalize::normalize_route;
use crate::server_routes::source::{discover_source_files_from_visible, relative_string};
use crate::server_routes::types::{
    Diagnostic, Edge, EdgeKind, RelationshipEdge, RelationshipNode, ServerRoute, Severity, Summary,
};
use anyhow::Context;
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum RelatedDirection {
    Deps,
    Dependents,
    Both,
}

/// Request-scoped server analysis inputs shared by route and contract reports.
#[doc(hidden)]
pub struct PreparedServerAnalysis {
    pub root: PathBuf,
    pub source_files: std::sync::Arc<Vec<PathBuf>>,
    pub tsconfig: TsConfig,
    pub config: Option<crate::config::v2::NoMistakesConfig>,
    pub facts: crate::codebase::ts_source::facts::TsFactMap,
    pub client_relationships: PreparedClientRelationships,
    pub session: std::sync::Arc<crate::codebase::analysis_session::AnalysisSession>,
}

include!("graph_prepare.rs");
include!("graph_client_relationships.rs");

pub fn analyze_project(
    root: &Path,
    tsconfig_path: Option<&Path>,
    filters: &[String],
) -> anyhow::Result<ProjectReport> {
    let prepared = prepare_analysis(root, tsconfig_path)?;
    analyze_project_with_prepared(&prepared, filters)
}

#[doc(hidden)]
pub fn analyze_project_indexed(
    root: &Path,
    tsconfig_path: Option<&Path>,
    filters: &[String],
) -> anyhow::Result<PreparedProjectReport> {
    let prepared = prepare_analysis(root, tsconfig_path)?;
    analyze_project_with_prepared_indexed(&prepared, filters)
}

#[doc(hidden)]
pub fn analyze_project_with_prepared(
    prepared: &PreparedServerAnalysis,
    filters: &[String],
) -> anyhow::Result<ProjectReport> {
    analyze_project_with_prepared_inner(prepared, filters, build_report_with_session)
}

#[doc(hidden)]
pub fn analyze_project_with_prepared_indexed(
    prepared: &PreparedServerAnalysis,
    filters: &[String],
) -> anyhow::Result<PreparedProjectReport> {
    analyze_project_with_prepared_inner(prepared, filters, build_prepared_report)
}

fn analyze_project_with_prepared_inner<T>(
    prepared: &PreparedServerAnalysis,
    filters: &[String],
    builder: impl FnOnce(
        &PreparedServerAnalysis,
        &mut HashMap<PathBuf, FileFacts>,
        &HashMap<PathBuf, Vec<crate::codebase::lang_frontends::NativeHttpCallFact>>,
        &[PathBuf],
    ) -> T,
) -> anyhow::Result<T> {
    let root = &prepared.root;
    let config_route_filter = prepared
        .config
        .as_ref()
        .and_then(|config| build_filter(&ConfigView::new(config).server_route_globs()).ok())
        .flatten();
    let test_filter = prepared
        .config
        .as_ref()
        .map(|config| prepared.session.test_file_filter(root, config));
    let filter = build_filter(filters)?;
    let client_paths = client_source_paths(prepared, filter.as_ref(), test_filter.as_deref());
    let mut facts = HashMap::new();
    for path in prepared.source_files.iter() {
        let rel = path.strip_prefix(root).unwrap_or(path);
        let matches_config = config_route_filter
            .as_ref()
            .map(|filter| filter.is_match(rel))
            .unwrap_or(true);
        let matches_cli = filter
            .as_ref()
            .map(|filter| filter.is_match(rel))
            .unwrap_or(true);
        let is_test = test_filter
            .as_ref()
            .is_some_and(|filter| filter.is_match(root, path));
        if matches_config && !is_test {
            let Some(source) = prepared.facts.get(path) else {
                continue;
            };
            if let Some(message) = &source.operational_error {
                let mut failed = FileFacts::default();
                failed.diagnostics.push((1, message.clone()));
                facts.insert(path.clone(), failed);
            } else if let Some(routes) = &source.server_routes {
                if matches_cli {
                    facts.insert(path.clone(), routes.clone());
                } else if autoload::is_index(path)
                    || !routes.hono_exports.is_empty()
                    || !routes.autoloads.is_empty()
                    || !routes.plugin_mounts.is_empty()
                    || !routes.plugin_stars.is_empty()
                    || !routes.reexports.is_empty()
                    || !routes.exports.is_empty()
                    || !routes.hono_mount_lines.is_empty()
                    || !routes.express_mounts.is_empty()
                    || !routes.dynamic_mount_lines.is_empty()
                    || !routes.commonjs_mounts.is_empty()
                    || routes.commonjs_export.is_some()
                    || routes.commonjs_middleware
                    || routes.commonjs_forwards.is_some()
                {
                    facts.insert(path.clone(), super::model::mount_evidence(routes));
                }
            }
        }
    }
    let mut native_calls = HashMap::new();
    crate::server_routes::lang::merge_language_route_facts_with_calls(
        prepared,
        &mut facts,
        Some(&mut native_calls),
        filter.as_ref(),
    );
    crate::server_routes::remix::merge_remix_route_facts(prepared, &mut facts, filter.as_ref());
    Ok(builder(prepared, &mut facts, &native_calls, &client_paths))
}

pub fn public_node(root: &Path, node: &RelationshipNode) -> String {
    match node {
        RelationshipNode::File(file) => relative_string(root, file),
        RelationshipNode::Route(route) => route.clone(),
    }
}

mod callbacks;
mod plugin_exports;
mod plugins;
mod propagation;
include!("graph_route_defs.rs");

include!("graph_report.rs");

pub fn configure_fact_context(
    context: &mut crate::codebase::ts_source::facts::TsFactContext,
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
) {
    configure_route_filter(context, config, || TestFileFilter::new(root, config));
}

fn configure_route_filter(
    context: &mut crate::codebase::ts_source::facts::TsFactContext,
    config: &crate::config::v2::NoMistakesConfig,
    test_filter: impl FnOnce() -> TestFileFilter,
) {
    if let Some(glob) = build_filter(&ConfigView::new(config).server_route_globs())
        .ok()
        .flatten()
    {
        context.set_server_route_filter(glob, Some(test_filter()));
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "graph_tests.rs"]
mod graph_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod fastify_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod inline_commonjs_tests;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
