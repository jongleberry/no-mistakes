use super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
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
    pattern: String,
}

type InterceptedByOwner<'a> = FxHashMap<PathBuf, Vec<InterceptedPage<'a>>>;

fn is_page_file(relative: &Path) -> bool {
    let dot_dir = relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|c| c.as_os_str().to_str().is_some_and(|n| n.starts_with('.')));
    !dot_dir
        && relative.file_stem().and_then(|s| s.to_str()) == Some("page")
        && relative
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| matches!(ext, "tsx" | "ts" | "jsx" | "js"))
}

fn collect_intercepted_pages<'a>(
    frontend_root: &Path,
    all_files: &'a HashSet<PathBuf>,
) -> InterceptedByOwner<'a> {
    use crate::codebase::ts_routes::defs_frontend;
    let mut by_owner: InterceptedByOwner<'a> = fx_map();
    for file in all_files {
        let Ok(rel) = file.strip_prefix(frontend_root) else {
            continue;
        };
        let Some(owner_rel) = is_page_file(rel)
            .then(|| defs_frontend::intercepting_owner_dir(rel))
            .flatten()
        else {
            continue;
        };
        let owner_dir = frontend_root.join(owner_rel);
        by_owner
            .entry(owner_dir)
            .or_default()
            .push(InterceptedPage {
                file,
                pattern: defs_frontend::path_to_route_pattern(rel),
            });
    }
    by_owner
}

fn intercepted_pages_for_opened<'a>(
    page_file: &Path,
    frontend_root: &Path,
    by_owner: &'a InterceptedByOwner<'a>,
) -> Vec<&'a PathBuf> {
    use crate::codebase::ts_routes::defs_frontend;
    if by_owner.is_empty() {
        return Vec::new();
    }
    let Ok(opened_rel) = page_file.strip_prefix(frontend_root) else {
        return Vec::new();
    };
    let opened_pattern = defs_frontend::path_to_route_pattern(opened_rel);
    let mut matched = Vec::new();
    let mut current = page_file.parent();
    while let Some(dir) = current {
        if !dir.starts_with(frontend_root) {
            break;
        }
        if let Some(targets) = by_owner.get(dir) {
            for target in targets {
                if target.file.as_path() != page_file
                    && !defs_frontend::same_route_shape(&opened_pattern, &target.pattern)
                {
                    matched.push(target.file);
                }
            }
        }
        current = dir.parent();
    }
    matched
}

/// These pages, with the layouts around each and any intercepted slots owned
/// by an ancestor layout (leaving out slots with the same route shape as the
/// opened page).
pub(super) fn with_layouts(
    mut pages: Vec<PathBuf>,
    frontend_root: &Path,
    all_files: &HashSet<PathBuf>,
) -> Arc<Vec<PathBuf>> {
    let by_owner = collect_intercepted_pages(frontend_root, all_files);
    let mut extras: Vec<PathBuf> = pages
        .iter()
        .flat_map(|page| collect_layout_chain_files_from_file_set(page, frontend_root, all_files))
        .collect();
    let mut seen_slots = fx_set();
    for page in &pages {
        for slot_page in intercepted_pages_for_opened(page, frontend_root, &by_owner) {
            if seen_slots.insert(slot_page) {
                extras.push(slot_page.clone());
                extras.extend(collect_layout_chain_files_from_file_set(
                    slot_page,
                    frontend_root,
                    all_files,
                ));
            }
        }
    }
    pages.extend(extras);
    pages.sort_unstable();
    pages.dedup();
    Arc::new(pages)
}

/// Link each spec to the page it opens and any Next config that routed it.
/// Only the page owns layouts and their intercepted slots. Exclude slots
/// with the same route shape as the opened page.
pub(super) fn route_and_layout_edges(
    opened: &[(PathBuf, PathBuf, Option<&Path>)],
    frontend_root: &Path,
    all_files: &HashSet<PathBuf>,
    interner: &PathInterner,
) -> Vec<Edge> {
    let node = |file: &Path| NodeId::file_in(interner, file);
    let mut edges: Vec<_> = opened
        .par_iter()
        .flat_map_iter(|(spec, page, config)| {
            std::iter::once(page.as_path())
                .chain(*config)
                .map(move |file| (node(spec), node(file), EdgeKind::RouteTest))
        })
        .collect();
    let by_owner = collect_intercepted_pages(frontend_root, all_files);
    // Many tests open the same page, and only the page decides its layouts.
    let pages: HashSet<_> = opened.iter().map(|(_, page_file, _)| page_file).collect();
    let page_matches: Vec<(&PathBuf, Vec<&PathBuf>)> = pages
        .into_par_iter()
        .map(|page_file| {
            let slots = intercepted_pages_for_opened(page_file, frontend_root, &by_owner);
            (page_file, slots)
        })
        .collect();
    let mut linked_intercepted: FxHashSet<&PathBuf> = fx_set();
    for (_, slots) in &page_matches {
        linked_intercepted.extend(slots.iter().copied());
    }
    edges.par_extend(
        page_matches
            .into_par_iter()
            .flat_map_iter(|(page_file, slots)| {
                let page = node(page_file);
                collect_layout_chain_files_from_file_set(page_file, frontend_root, all_files)
                    .into_iter()
                    .chain(slots.into_iter().cloned())
                    .map(move |layout_file| (page.clone(), node(&layout_file), EdgeKind::Layout))
            }),
    );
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
