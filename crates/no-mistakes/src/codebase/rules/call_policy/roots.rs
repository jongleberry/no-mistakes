use super::super::path_filter::GlobMatcher;
use super::root::{catalog_names, PlaywrightRoot, Root};
use super::root_files::{excludes_root, reject_parse_error, require_file};
use crate::codebase::dependencies::graph::{CallRoot, DepGraph, NodeId};
use crate::config::v2::schema::StringOrList;
use anyhow::{bail, Context, Result};
use std::path::{Path, PathBuf};

pub struct ExpandRequest<'a> {
    pub rule: &'a str,
    /// Accept a root file that has no call site, such as an import-only test.
    pub allow_sourceless: bool,
    pub root: &'a Path,
    pub roots: &'a [Root],
    pub exclude_roots: Option<&'a StringOrList>,
    pub graph: &'a DepGraph,
    pub vitest: Option<&'a super::super::PreparedVitestProjectCatalog>,
    pub playwright: Option<&'a super::super::PreparedPlaywrightProjectCatalog>,
    pub graph_files: &'a [PathBuf],
    pub target_roots: &'a [PathBuf],
}

pub fn expand(input: ExpandRequest<'_>) -> Result<Vec<NodeId>> {
    expand_with_files(input).map(|(nodes, _)| nodes)
}

/// Expanded call roots plus the source files the selectors named, including
/// files that have no call site and so contribute no call node.
pub fn expand_with_files(input: ExpandRequest<'_>) -> Result<(Vec<NodeId>, Vec<PathBuf>)> {
    expand_with_callbacks(input, |_, _| bail!("callbackOf requires forbidden-calls"))
}

pub fn expand_with_callbacks(
    input: ExpandRequest<'_>,
    select: impl FnMut(&super::root::CallbackSelector, &[PathBuf]) -> Result<Vec<NodeId>>,
) -> Result<(Vec<NodeId>, Vec<PathBuf>)> {
    expand_mapped(input, select, |_, node| node)
}

pub fn expand_mapped<T: Ord>(
    input: ExpandRequest<'_>,
    mut select: impl FnMut(&super::root::CallbackSelector, &[PathBuf]) -> Result<Vec<NodeId>>,
    map: impl Fn(Option<&Path>, NodeId) -> T,
) -> Result<(Vec<T>, Vec<PathBuf>)> {
    let graph = input.graph;
    expand_projected(
        input,
        |root, callback| match (root, callback) {
            (CallRoot::Files { files }, Some(selector)) => select(selector, files).map(Some),
            _ => Ok(Some(graph.expand_call_roots(std::slice::from_ref(root)))),
        },
        map,
    )
}

/// Project while the selector is still known. A file node alone cannot
/// distinguish a module selector from a whole-file selector. None means
/// the projection reported an unreadable source through its own policy.
#[doc(hidden)]
pub fn expand_projected<T: Ord>(
    input: ExpandRequest<'_>,
    mut project: impl FnMut(
        &CallRoot,
        Option<&super::root::CallbackSelector>,
    ) -> Result<Option<Vec<NodeId>>>,
    map: impl Fn(Option<&Path>, NodeId) -> T,
) -> Result<(Vec<T>, Vec<PathBuf>)> {
    let mut nodes = Vec::new();
    let mut selected_callbacks = false;
    let exclude_roots = input
        .exclude_roots
        .map(|patterns| patterns.values())
        .unwrap_or_default();
    let exclude_roots = GlobMatcher::new(&exclude_roots, &format!("{} excludeRoots", input.rule))?;
    let mut call_roots = Vec::new();
    let mut skipped_unknown = false;
    for selector in input.roots {
        if let Some(call_root) =
            expand_selector(&input, selector, &exclude_roots, &mut skipped_unknown)?
        {
            if let Root::Callback(root) = selector {
                selected_callbacks = true;
                nodes.extend(
                    project(&call_root, Some(&root.callback_of))?
                        .unwrap_or_default()
                        .into_iter()
                        .map(|node| map(None, node)),
                );
            } else {
                call_roots.push(call_root);
            }
        }
    }
    if call_roots.is_empty() && !selected_callbacks && skipped_unknown {
        return Ok((Vec::new(), Vec::new()));
    }
    if call_roots.is_empty() && !selected_callbacks {
        bail!("{}: excludeRoots excluded all configured roots", input.rule);
    }
    let mut files = Vec::new();
    for call_root in call_roots {
        match &call_root {
            CallRoot::File(file) | CallRoot::Module(file) => files.push(file.clone()),
            CallRoot::Function { file, .. } => files.push(file.clone()),
            CallRoot::Files { files: selected } => files.extend(selected.iter().cloned()),
        }
        let Some(expanded) = project(&call_root, None)? else {
            continue;
        };
        if expanded.is_empty() && !input.allow_sourceless {
            bail!(
                "{}: a configured root resolves to no callable source",
                input.rule
            );
        }
        let origin = match &call_root {
            CallRoot::Function { file, .. } => Some(file.as_path()),
            _ => None,
        };
        nodes.extend(expanded.into_iter().map(|node| map(origin, node)));
    }
    nodes.sort();
    nodes.dedup();
    files.sort();
    files.dedup();
    Ok((nodes, files))
}

include!("expand_selector.rs");
include!("collection_root.rs");
