use super::config::SvelteKitConfig;
use super::routes::{classify_route_file, SvelteRouteFileKind};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

#[path = "layouts_hooks.rs"]
mod hooks;
pub use hooks::{collect_hook_files, collect_root_hooks_and_params};
#[path = "layouts_resolve.rs"]
mod resolve;
use resolve::ParamIndex;

#[derive(Default)]
struct DirLayouts {
    layouts: Vec<PathBuf>,
    errors: Vec<PathBuf>,
    reset_layouts: Vec<(PathBuf, String)>,
    page_reset: Option<String>,
}

/// Per-app index of SvelteKit layout, error boundary, reset, hook, and param
/// matcher files so route expansion avoids rescanning `all_files` per route.
pub struct SvelteKitLayoutIndex {
    routes_dir: PathBuf,
    by_dir: HashMap<PathBuf, DirLayouts>,
    page_hooks: Vec<PathBuf>,
    endpoint_hooks: Vec<PathBuf>,
    params: ParamIndex,
}

impl SvelteKitLayoutIndex {
    pub fn build(
        routes_dir: &Path,
        package_root: &Path,
        config: &SvelteKitConfig,
        all_files: &HashSet<PathBuf>,
    ) -> Self {
        let routes_dir = normalize_path(routes_dir);
        let package_root = normalize_path(package_root);
        let mut by_dir: HashMap<PathBuf, DirLayouts> = HashMap::new();
        for file in all_files {
            if !file.starts_with(&routes_dir) {
                continue;
            }
            let (Some(dir), Some(name)) =
                (file.parent(), file.file_name().and_then(|n| n.to_str()))
            else {
                continue;
            };
            let Some(kind) = classify_route_file(name, config) else {
                continue;
            };
            let entry = by_dir.entry(dir.to_path_buf()).or_default();
            match kind {
                SvelteRouteFileKind::PageComponent { reset: Some(r) } => {
                    if entry.page_reset.as_ref().is_none_or(|cur| r < *cur) {
                        entry.page_reset = Some(r);
                    }
                }
                SvelteRouteFileKind::LayoutComponent { reset: Some(r) } => {
                    entry.reset_layouts.push((file.clone(), r));
                }
                SvelteRouteFileKind::LayoutComponent { reset: None }
                | SvelteRouteFileKind::LayoutUniversal
                | SvelteRouteFileKind::LayoutServer => entry.layouts.push(file.clone()),
                SvelteRouteFileKind::Error => entry.errors.push(file.clone()),
                _ => {}
            }
        }
        for entry in by_dir.values_mut() {
            entry.layouts.sort();
            entry.errors.sort();
            entry.reset_layouts.sort();
        }
        let page_hooks = collect_hook_files(&package_root, config, all_files, true);
        let endpoint_hooks = collect_hook_files(&package_root, config, all_files, false);
        let params = ParamIndex::build(&package_root, config, all_files);
        Self {
            routes_dir,
            by_dir,
            page_hooks,
            endpoint_hooks,
            params,
        }
    }

    pub fn collect_for_route(
        &self,
        route_file: &Path,
        config: &SvelteKitConfig,
        all_files: &HashSet<PathBuf>,
    ) -> Vec<PathBuf> {
        let route_file = normalize_path(route_file);
        let kind = route_file
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(|name| classify_route_file(name, config));
        let is_page = kind.as_ref().is_some_and(SvelteRouteFileKind::is_page);
        let mut out = Vec::new();
        if is_page {
            self.collect_page_layouts(&route_file, &mut out);
            out.extend(self.page_hooks.iter().cloned());
        } else {
            out.extend(self.endpoint_hooks.iter().cloned());
        }
        if let Ok(rel) = route_file.strip_prefix(&self.routes_dir) {
            let dir = rel.parent().unwrap_or_else(|| Path::new(""));
            self.params
                .collect_for_route(dir, config, all_files, &mut out);
        }
        out.sort();
        out.dedup();
        out
    }

    fn collect_page_layouts(&self, route_file: &Path, out: &mut Vec<PathBuf>) {
        let Some(start_dir) = route_file.parent() else {
            return;
        };
        let mut target_segment = self
            .by_dir
            .get(start_dir)
            .and_then(|d| d.page_reset.clone());
        let mut current = Some(start_dir);
        while let Some(dir) = current {
            if !dir.starts_with(&self.routes_dir) {
                break;
            }
            let dir_segment = if dir == self.routes_dir {
                ""
            } else {
                dir.file_name().and_then(|n| n.to_str()).unwrap_or("")
            };
            if target_segment.is_none() || target_segment.as_deref() == Some(dir_segment) {
                let mut has_layout = false;
                let mut next_reset = None;
                if let Some(entry) = self.by_dir.get(dir) {
                    out.extend(entry.errors.iter().cloned());
                    if !entry.layouts.is_empty() {
                        has_layout = true;
                        out.extend(entry.layouts.iter().cloned());
                    }
                    for (file, reset) in &entry.reset_layouts {
                        has_layout = true;
                        out.push(file.clone());
                        next_reset = Some(reset.clone());
                    }
                }
                target_segment = if has_layout { next_reset } else { None };
            }
            if dir == self.routes_dir {
                break;
            }
            current = dir.parent();
        }
    }
}

/// Collect all SvelteKit layouts, error boundaries, hooks, and param matchers
/// that apply to `route_file`.
pub fn collect_layout_and_hook_files(
    route_file: &Path,
    routes_dir: &Path,
    package_root: &Path,
    config: &SvelteKitConfig,
    all_files: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    SvelteKitLayoutIndex::build(routes_dir, package_root, config, all_files)
        .collect_for_route(route_file, config, all_files)
}
