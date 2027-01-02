use super::{classify_route_file, valid_reset_name, SvelteKitConfig, SvelteRouteFileKind};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::{Path, PathBuf};

pub(in crate::sveltekit) fn is_ignored_route_artifact(file_name: &str) -> bool {
    file_name.contains(".test.")
        || file_name.contains(".spec.")
        || file_name.contains(".stories.")
        || file_name.ends_with(".d.ts")
}

fn is_script_ext(ext: &str) -> bool {
    matches!(
        ext,
        "js" | "ts" | "mjs" | "cjs" | "mts" | "cts" | "jsx" | "tsx"
    )
}

pub(super) fn classify_unreadable_extension(
    file_name: &str,
    config: &SvelteKitConfig,
) -> Option<SvelteRouteFileKind> {
    let (stem, ext) = file_name.rsplit_once('.')?;
    if ext.is_empty() || stem.is_empty() {
        return None;
    }
    if config.module_extensions_unreadable() {
        match stem {
            "+server" => return Some(SvelteRouteFileKind::Endpoint),
            "+page.server" => return Some(SvelteRouteFileKind::PageServer),
            "+layout.server" => return Some(SvelteRouteFileKind::LayoutServer),
            "+page" => {
                return Some(
                    if config.component_extensions_unreadable() && !is_script_ext(ext) {
                        SvelteRouteFileKind::PageComponent { reset: None }
                    } else {
                        SvelteRouteFileKind::PageUniversal
                    },
                );
            }
            "+layout" => {
                return Some(
                    if config.component_extensions_unreadable() && !is_script_ext(ext) {
                        SvelteRouteFileKind::LayoutComponent { reset: None }
                    } else {
                        SvelteRouteFileKind::LayoutUniversal
                    },
                );
            }
            _ => {}
        }
    }
    if config.component_extensions_unreadable() {
        if stem == "+error" {
            return Some(SvelteRouteFileKind::Error);
        }
        if stem == "+page" {
            return Some(SvelteRouteFileKind::PageComponent { reset: None });
        }
        if let Some(reset) = stem.strip_prefix("+page@") {
            return valid_reset_name(reset).then(|| SvelteRouteFileKind::PageComponent {
                reset: Some(reset.to_string()),
            });
        }
        if stem == "+layout" {
            return Some(SvelteRouteFileKind::LayoutComponent { reset: None });
        }
        if let Some(reset) = stem.strip_prefix("+layout@") {
            return valid_reset_name(reset).then(|| SvelteRouteFileKind::LayoutComponent {
                reset: Some(reset.to_string()),
            });
        }
    }
    None
}

pub fn collect_all_route_files_under_root(
    package_root: &Path,
    config: &SvelteKitConfig,
    visible_paths: &[PathBuf],
    is_file: impl Fn(&Path) -> bool,
) -> Vec<PathBuf> {
    let root = normalize_path(package_root);
    let mut files: Vec<PathBuf> = visible_paths
        .iter()
        .filter(|file| {
            let norm = normalize_path(file);
            let Ok(rel) = norm.strip_prefix(&root) else {
                return false;
            };
            if has_dot_dir(rel) {
                return false;
            }
            let Some(name) = rel.file_name().and_then(|n| n.to_str()) else {
                return false;
            };
            classify_route_file(name, config).is_some() && is_file(file)
        })
        .cloned()
        .collect();
    files.sort();
    files.dedup();
    files
}

pub(in crate::sveltekit) fn has_dot_dir(relative: &Path) -> bool {
    relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|c| c.as_os_str().to_str().is_some_and(|n| n.starts_with('.')))
}
