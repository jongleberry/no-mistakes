use std::path::{Path, PathBuf};

pub const NEXT_CONFIG_NAMES: &[&str] = &[
    "next.config.js",
    "next.config.mjs",
    "next.config.ts",
    "next.config.mts",
];

pub fn infer_framework_root_from_visible(
    root: &Path,
    visible_paths: &[PathBuf],
    config_names: &[&str],
    filter: impl Fn(&Path) -> bool,
) -> Option<PathBuf> {
    let mut roots = visible_paths
        .iter()
        .filter(|path| path.starts_with(root))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| config_names.contains(&name))
        })
        .filter(|path| filter(path))
        .filter_map(|path| path.parent().map(Path::to_path_buf))
        .collect::<Vec<_>>();
    roots.sort();
    roots.dedup();
    match roots.as_slice() {
        [root] => Some(root.clone()),
        _ => None,
    }
}

pub fn infer_nextjs_root_from_visible(root: &Path, visible_paths: &[PathBuf]) -> Option<PathBuf> {
    infer_framework_root_from_visible(root, visible_paths, NEXT_CONFIG_NAMES, |_| true)
}
