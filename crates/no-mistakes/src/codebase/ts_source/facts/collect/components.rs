use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::{ImportResolution, VisiblePathLookup};
use crate::codebase::ts_source::facts::{TsFactContext, TsFactMap, TsFactPlan};
use crate::codebase::ts_source::SourceStore;
use crate::codebase::workspace_resolution::IndexedWorkspaceMap;
use std::path::{Path, PathBuf};
use swc_next_markup_parser::Dialect;

mod expand;
mod mdx;
mod mdx_expressions;
mod script;
pub(crate) use expand::{expand, expand_missing_with_resolver};
pub(crate) use script::{project, project_with_tags, script};

pub(crate) struct ExpandMissingRequest<'a> {
    pub(crate) seed_paths: &'a [PathBuf],
    pub(crate) lookup: &'a dyn TsFactLookup,
    pub(crate) resolver: &'a dyn ImportResolution,
    pub(crate) workspace: &'a IndexedWorkspaceMap,
    pub(crate) visible: &'a dyn VisiblePathLookup,
    pub(crate) session: &'a AnalysisSession,
    pub(crate) plan: TsFactPlan,
    pub(crate) context: &'a TsFactContext,
    pub(crate) sources: &'a SourceStore,
}

pub(crate) struct ComponentExpansion {
    pub(crate) extra: TsFactMap,
    pub(crate) gaps: Vec<(PathBuf, String)>,
}

pub(crate) fn record_expansion_gaps(facts: &mut TsFactMap, gaps: Vec<(PathBuf, String)>) {
    for (path, message) in gaps {
        if let Some(file_facts) = facts.get_mut(&path) {
            file_facts.component_resource_gap.get_or_insert(message);
        }
    }
}

pub(crate) fn apply_expansion(facts: &mut TsFactMap, expansion: ComponentExpansion) {
    if !expansion.extra.is_empty() {
        facts.extend(expansion.extra);
    }
    record_expansion_gaps(facts, expansion.gaps);
}

fn workspace_gap_message(spec: &str) -> String {
    format!("workspace component import could not be resolved inside the repository: {spec}")
}

pub(crate) fn is_mdx(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("mdx")
}

pub fn is_component(path: &Path) -> bool {
    dialect(path).is_some() || is_mdx(path)
}

fn is_component_specifier(spec: &str) -> bool {
    let trimmed = spec.split(['?', '#']).next().unwrap_or(spec);
    is_component(Path::new(trimmed))
}

fn dialect(path: &Path) -> Option<Dialect> {
    match path.extension()?.to_str()? {
        "vue" => Some(Dialect::Vue),
        "astro" => Some(Dialect::Astro),
        "svelte" => Some(Dialect::Svelte),
        _ => None,
    }
}

fn is_script_type(value: Option<&str>) -> bool {
    let Some(value) = value else {
        return true;
    };
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "module"
            | "text/javascript"
            | "application/javascript"
            | "text/ecmascript"
            | "application/ecmascript"
    )
}

pub(crate) fn is_vue_or_svelte(path: &Path) -> bool {
    matches!(dialect(path), Some(Dialect::Vue | Dialect::Svelte))
}

/// Components can be filesystem entries with no incoming import to seed
/// expansion. Only reverse queries need to search these scripts for readers.
pub(crate) fn reader_sources(
    files: &crate::codebase::dependencies::graph::GraphFiles,
) -> std::borrow::Cow<'_, [PathBuf]> {
    let mut paths = std::borrow::Cow::Borrowed(files.indexable());
    for path in files.all() {
        if is_vue_or_svelte(path) {
            paths.to_mut().push(path.clone());
        }
    }
    paths
}
