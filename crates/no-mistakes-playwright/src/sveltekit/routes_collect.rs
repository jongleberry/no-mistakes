use super::{classify_route_file, SvelteKitConfig};
use no_mistakes_ts_facts::path_norm::normalize_path;
use std::path::{Path, PathBuf};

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

pub(super) fn has_dot_dir(relative: &Path) -> bool {
    relative
        .parent()
        .into_iter()
        .flat_map(Path::components)
        .any(|c| c.as_os_str().to_str().is_some_and(|n| n.starts_with('.')))
}
