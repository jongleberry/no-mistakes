use super::PathInterner;
use crate::codebase::dependencies::graph::{Edge, EdgeKind, NodeId};
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(crate) fn collect_layout_chain_files_from_file_set(
    route_file: &Path,
    frontend_root: &Path,
    all_files: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    let mut layout_files = Vec::new();
    let mut current = route_file.parent();
    while let Some(parent) = current {
        if !parent.starts_with(frontend_root) {
            break;
        }
        for stem in ["layout", "loading", "error", "not-found", "template"] {
            for ext in ["tsx", "ts", "jsx", "js"] {
                let layout_file = parent.join(format!("{stem}.{ext}"));
                if all_files.contains(&layout_file) {
                    layout_files.push(layout_file);
                }
            }
        }
        current = parent.parent();
    }
    layout_files
}

/// These pages, with the layouts around each.
pub(super) fn with_layouts(
    mut pages: Vec<PathBuf>,
    frontend_root: &Path,
    all_files: &HashSet<PathBuf>,
) -> Arc<Vec<PathBuf>> {
    let layouts: Vec<_> = pages
        .iter()
        .flat_map(|page| collect_layout_chain_files_from_file_set(page, frontend_root, all_files))
        .collect();
    pages.extend(layouts);
    pages.sort_unstable();
    pages.dedup();
    Arc::new(pages)
}

/// An edge from each test to the page it opens, and from each page to the
/// layouts around it.
pub(super) fn route_and_layout_edges(
    opened: &[(PathBuf, PathBuf)],
    frontend_root: &Path,
    all_files: &HashSet<PathBuf>,
    interner: &PathInterner,
) -> Vec<Edge> {
    let node = |file: &Path| NodeId::file_in(interner, file);
    let mut edges: Vec<_> = opened
        .par_iter()
        .map(|(test_file, page_file)| (node(test_file), node(page_file), EdgeKind::RouteTest))
        .collect();
    // Many tests open the same page, and only the page decides its layouts.
    let pages: HashSet<_> = opened.iter().map(|(_, page_file)| page_file).collect();
    edges.par_extend(pages.into_par_iter().flat_map_iter(|page_file| {
        let page = node(page_file);
        collect_layout_chain_files_from_file_set(page_file, frontend_root, all_files)
            .into_iter()
            .map(move |layout_file| (page.clone(), node(&layout_file), EdgeKind::Layout))
    }));
    edges
}
