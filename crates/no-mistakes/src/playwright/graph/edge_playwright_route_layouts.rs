use super::{Edge, EdgeKind, NodeId, PathInterner};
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

struct InterceptedPage<'a> {
    file: &'a PathBuf,
    owner_dir: PathBuf,
    pattern: String,
}

fn is_page_file(relative: &Path) -> bool {
    let under_dot_dir = relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|component| {
            component
                .as_os_str()
                .to_str()
                .is_some_and(|name| name.starts_with('.'))
        });
    !under_dot_dir
        && relative.file_stem().and_then(|s| s.to_str()) == Some("page")
        && relative
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| matches!(ext, "tsx" | "ts" | "jsx" | "js"))
}

fn collect_intercepted_pages<'a>(
    frontend_root: &Path,
    all_files: &'a HashSet<PathBuf>,
) -> Vec<InterceptedPage<'a>> {
    use crate::codebase::ts_routes::defs_frontend;
    all_files
        .iter()
        .filter_map(|file| {
            let relative = file.strip_prefix(frontend_root).ok()?;
            if !is_page_file(relative) {
                return None;
            }
            let owner_rel = defs_frontend::intercepting_owner_dir(relative)?;
            let owner_dir = if owner_rel.as_os_str().is_empty() {
                frontend_root.to_path_buf()
            } else {
                frontend_root.join(owner_rel)
            };
            Some(InterceptedPage {
                file,
                owner_dir,
                pattern: defs_frontend::path_to_route_pattern(relative),
            })
        })
        .collect()
}

fn intercepted_pages_for_opened<'a>(
    page_file: &Path,
    frontend_root: &Path,
    intercepted: &'a [InterceptedPage<'a>],
) -> Vec<&'a PathBuf> {
    use crate::codebase::ts_routes::defs_frontend;
    if intercepted.is_empty() {
        return Vec::new();
    }
    let (Ok(opened_rel), Some(opened_dir)) =
        (page_file.strip_prefix(frontend_root), page_file.parent())
    else {
        return Vec::new();
    };
    let opened_pattern = defs_frontend::path_to_route_pattern(opened_rel);
    intercepted
        .iter()
        .filter(|target| {
            target.file.as_path() != page_file
                && opened_dir.starts_with(&target.owner_dir)
                && !defs_frontend::same_route_shape(&opened_pattern, &target.pattern)
        })
        .map(|target| target.file)
        .collect()
}

/// These pages, with the layouts around each and any intercepted slots owned
/// by an ancestor layout.
pub(super) fn with_layouts(
    mut pages: Vec<PathBuf>,
    frontend_root: &Path,
    all_files: &HashSet<PathBuf>,
) -> Arc<Vec<PathBuf>> {
    let intercepted = collect_intercepted_pages(frontend_root, all_files);
    let mut extras: Vec<PathBuf> = pages
        .iter()
        .flat_map(|page| collect_layout_chain_files_from_file_set(page, frontend_root, all_files))
        .collect();
    for page in &pages {
        for slot_page in intercepted_pages_for_opened(page, frontend_root, &intercepted) {
            extras.push(slot_page.clone());
            extras.extend(collect_layout_chain_files_from_file_set(
                slot_page,
                frontend_root,
                all_files,
            ));
        }
    }
    pages.extend(extras);
    pages.sort_unstable();
    pages.dedup();
    Arc::new(pages)
}

/// An edge from each test to the page it opens, and from each page to the
/// layouts around it and any intercepted slot pages owned by its layouts.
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
    let intercepted = collect_intercepted_pages(frontend_root, all_files);
    // Many tests open the same page, and only the page decides its layouts.
    let pages: HashSet<_> = opened.iter().map(|(_, page_file)| page_file).collect();
    let linked_intercepted: HashSet<&PathBuf> = pages
        .iter()
        .flat_map(|page_file| intercepted_pages_for_opened(page_file, frontend_root, &intercepted))
        .collect();
    edges.par_extend(pages.into_par_iter().flat_map_iter(|page_file| {
        let page = node(page_file);
        collect_layout_chain_files_from_file_set(page_file, frontend_root, all_files)
            .into_iter()
            .chain(
                intercepted_pages_for_opened(page_file, frontend_root, &intercepted)
                    .into_iter()
                    .cloned(),
            )
            .map(move |layout_file| (page.clone(), node(&layout_file), EdgeKind::Layout))
    }));
    edges.par_extend(
        linked_intercepted
            .into_par_iter()
            .flat_map_iter(|intercepted_file| {
                let page = node(intercepted_file);
                collect_layout_chain_files_from_file_set(intercepted_file, frontend_root, all_files)
                    .into_iter()
                    .map(move |layout_file| (page.clone(), node(&layout_file), EdgeKind::Layout))
            }),
    );
    edges
}
