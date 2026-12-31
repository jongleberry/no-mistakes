use super::config::{ConfigValue, SvelteKitConfig};
use super::routes::{classify_route_file, SvelteRouteFileKind};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[path = "layouts_resolve.rs"]
mod resolve;
use resolve::{collect_param_matchers, find_reset_target, is_params_entry, resolve_entry};

/// Collect all SvelteKit layouts, error boundaries, hooks, and param matchers
/// that apply to `route_file`.
pub fn collect_layout_and_hook_files(
    route_file: &Path,
    routes_dir: &Path,
    package_root: &Path,
    config: &SvelteKitConfig,
    all_files: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    let route_file = normalize_path(route_file);
    let routes_dir = normalize_path(routes_dir);
    let package_root = normalize_path(package_root);
    let kind = route_file
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(|name| classify_route_file(name, config));
    let is_page = kind.as_ref().is_some_and(SvelteRouteFileKind::is_page);
    let mut out = Vec::new();
    if is_page {
        collect_page_layouts(&route_file, &routes_dir, config, all_files, &mut out);
    }
    out.extend(collect_hook_files(
        &package_root,
        config,
        all_files,
        is_page,
    ));
    if let Ok(rel) = route_file.strip_prefix(&routes_dir) {
        let dir = rel.parent().unwrap_or_else(|| Path::new(""));
        collect_param_matchers(dir, &package_root, config, all_files, &mut out);
    }
    out.sort();
    out.dedup();
    out
}

pub fn collect_hook_files(
    package_root: &Path,
    config: &SvelteKitConfig,
    all_files: &HashSet<PathBuf>,
    include_client: bool,
) -> Vec<PathBuf> {
    let (server, client, universal) = config.effective_hooks();
    let module_exts = config.module_extensions();
    let mut out = Vec::new();
    let mut any_unreadable = false;
    let mut add = |val: ConfigValue<String>| match val {
        ConfigValue::Known(rel) => {
            if let Some(found) = resolve_entry(&package_root.join(rel), &module_exts, all_files) {
                out.push(found);
            }
        }
        ConfigValue::Unreadable(_) => any_unreadable = true,
        ConfigValue::Absent => {}
    };
    add(server);
    add(universal);
    if include_client {
        add(client);
    }
    if any_unreadable {
        for file in all_files {
            if !file.starts_with(package_root) {
                continue;
            }
            let Some(stem) = file.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some(ext) = file.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let dot_ext = format!(".{ext}");
            if module_exts.contains(&dot_ext.as_str())
                && (stem == "hooks.server"
                    || stem == "hooks"
                    || (include_client && stem == "hooks.client"))
            {
                out.push(file.clone());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn collect_root_hooks_and_params(
    package_root: &Path,
    config: &SvelteKitConfig,
    all_files: &HashSet<PathBuf>,
) -> Vec<PathBuf> {
    let mut out = collect_hook_files(package_root, config, all_files, true);
    let module_exts = config.module_extensions();
    if let ConfigValue::Known(rel) = config.effective_params_dir() {
        let params_dir = package_root.join(rel);
        for file in all_files {
            if file.starts_with(&params_dir) || is_params_entry(&params_dir, file, &module_exts) {
                out.push(file.clone());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn collect_page_layouts(
    route_file: &Path,
    routes_dir: &Path,
    config: &SvelteKitConfig,
    all_files: &HashSet<PathBuf>,
    out: &mut Vec<PathBuf>,
) {
    let Some(start_dir) = route_file.parent() else {
        return;
    };
    let comp_exts = config.component_extensions();
    let mod_exts = config.module_extensions();
    let mut target_segment = find_reset_target(start_dir, "+page@", &comp_exts, all_files);
    let mut current = Some(start_dir);
    while let Some(dir) = current {
        if !dir.starts_with(routes_dir) {
            break;
        }
        let dir_segment = if dir == routes_dir {
            ""
        } else {
            dir.file_name().and_then(|n| n.to_str()).unwrap_or("")
        };
        if target_segment.is_none() || target_segment.as_deref() == Some(dir_segment) {
            let mut has_layout = false;
            for ext in &comp_exts {
                for base in ["+layout", "+error"] {
                    let candidate = dir.join(format!("{base}{ext}"));
                    if all_files.contains(&candidate) {
                        has_layout |= base == "+layout";
                        out.push(candidate);
                    }
                }
            }
            for ext in &mod_exts {
                for base in ["+layout", "+layout.server"] {
                    let candidate = dir.join(format!("{base}{ext}"));
                    if all_files.contains(&candidate) {
                        has_layout = true;
                        out.push(candidate);
                    }
                }
            }
            let mut next_reset = None;
            for file in all_files {
                if file.parent() != Some(dir) {
                    continue;
                }
                if let Some(name) = file.file_name().and_then(|n| n.to_str()) {
                    if let Some(SvelteRouteFileKind::LayoutComponent { reset }) =
                        classify_route_file(name, config)
                    {
                        if reset.is_some() {
                            has_layout = true;
                            out.push(file.clone());
                            next_reset = reset;
                        }
                    }
                }
            }
            target_segment = if has_layout { next_reset } else { None };
        }
        if dir == routes_dir {
            break;
        }
        current = dir.parent();
    }
}
