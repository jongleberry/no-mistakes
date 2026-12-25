//! Whether a call site's caller is a traversal source in a selected file.

use super::super::super::call_policy::site_source_node;
use crate::codebase::dependencies::graph::{NodeId, ResolvedCallSite};
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

/// Answers for one application's source set, remembering the last caller.
///
/// Building a caller's node normalizes its path and allocates, and one caller's
/// sites are usually adjacent in the graph (sorted by file and offset), so asking
/// once per site repeats that work for every policy.
pub(super) struct CallerSources<'s, 'a> {
    sources: &'s FxHashSet<NodeId>,
    last: Option<(&'a ResolvedCallSite, Option<NodeId>)>,
}

impl<'s, 'a> CallerSources<'s, 'a> {
    pub(super) fn new(sources: &'s FxHashSet<NodeId>) -> Self {
        Self {
            sources,
            last: None,
        }
    }

    /// The caller's node when its file is selected and it is a source.
    pub(super) fn source(
        &mut self,
        site: &'a ResolvedCallSite,
        selected: impl FnOnce(&'a ResolvedCallSite) -> bool,
    ) -> Option<&NodeId> {
        if !matches!(&self.last, Some((last, ..)) if same_caller(last, site)) {
            self.last = None;
        }
        let sources = self.sources;
        let (_, node) = self.last.get_or_insert_with(|| {
            let node = selected(site)
                .then(|| site_source_node(site))
                .filter(|node| sources.contains(node));
            (site, node)
        });
        node.as_ref()
    }
}

/// Byte equality of everything the file filter and `site_source_node` read.
fn same_caller(left: &ResolvedCallSite, right: &ResolvedCallSite) -> bool {
    left.caller_id == right.caller_id
        && left.caller == right.caller
        && left.file.as_os_str() == right.file.as_os_str()
}

/// The distinct files of the file roots, sorted.
pub(super) fn root_files(roots: &[NodeId]) -> Vec<PathBuf> {
    let mut files = roots
        .iter()
        .filter_map(|node| node.as_file().map(Path::to_path_buf))
        .collect::<Vec<_>>();
    files.sort();
    files.dedup();
    files
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
