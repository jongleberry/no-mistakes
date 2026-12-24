use super::options::{DEFAULT_APP_ROOT, DEFAULT_CONFIG_NAMES};
use std::path::{Path, PathBuf};

pub fn resolve_config_path(
    target_root: &Path,
    files: &[PathBuf],
    config_path: Option<&str>,
) -> Option<PathBuf> {
    if let Some(rel) = config_path.map(str::trim).filter(|value| !value.is_empty()) {
        let rel = rel.trim_start_matches("./");
        let candidate = normalize_option_path(target_root, rel);
        return files
            .iter()
            .find(|path| no_mistakes_ts_facts::path_norm::normalize_path(path) == candidate)
            .cloned();
    }
    let candidates = DEFAULT_CONFIG_NAMES.map(|name| normalize_option_path(target_root, name));
    // Normalizes each file once. The first name wins, then the first file.
    files
        .iter()
        .filter_map(|path| {
            let normalized = no_mistakes_ts_facts::path_norm::normalize_path(path);
            let name = candidates.iter().position(|name| *name == normalized)?;
            Some((name, path))
        })
        .min_by_key(|(name, _)| *name)
        .map(|(_, path)| path.clone())
}

fn normalize_option_path(target_root: &Path, rel: &str) -> PathBuf {
    no_mistakes_ts_facts::path_norm::normalize_path(&no_mistakes_rule_kernel::paths::resolve(
        target_root,
        Path::new(rel),
    ))
}

pub fn resolved_app_root(target_root: &Path, app_root: Option<&str>) -> PathBuf {
    let app_root = normalize_app_root(app_root);
    no_mistakes_ts_facts::path_norm::normalize_path(&no_mistakes_rule_kernel::paths::resolve(
        target_root,
        Path::new(app_root),
    ))
}

pub fn display_app_root(app_root: Option<&str>) -> String {
    let app_root = normalize_app_root(app_root);
    if app_root.is_empty() {
        DEFAULT_APP_ROOT.to_string()
    } else {
        no_mistakes_invocation::RepoPath::slash_portable_display(Path::new(app_root))
    }
}

fn normalize_app_root(app_root: Option<&str>) -> &str {
    app_root
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(DEFAULT_APP_ROOT)
        .trim_start_matches("./")
        .trim_end_matches('/')
}
