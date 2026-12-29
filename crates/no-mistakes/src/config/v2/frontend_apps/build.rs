use super::FrontendApp;
use crate::config::v2::schema::RewriteRule;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

pub(super) fn build_app(
    root: &Path,
    project: Option<String>,
    package_root: String,
    visible_paths: &[PathBuf],
    rewrites: &[RewriteRule],
) -> Result<FrontendApp> {
    let route_root = probe_route_root(root, &package_root, visible_paths)
        .unwrap_or_else(|| package_root.clone());
    Ok(FrontendApp {
        project,
        selector_roots: vec![package_root.clone()],
        root: package_root,
        route_root,
        rewrites: rewrites.to_vec(),
    })
}

/// Probe `<package_root>/src/app` then `<package_root>/app`, preferring
/// whichever actually has visible paths under it.
fn probe_route_root(root: &Path, package_root: &str, visible_paths: &[PathBuf]) -> Option<String> {
    for candidate in ["src/app", "app"] {
        let candidate_root = join_relative(package_root, candidate);
        let absolute = no_mistakes_rule_kernel::paths::normalize_path(&RepoPath::resolve_os_path(
            root,
            &candidate_root,
        ));
        let exists = visible_paths.iter().any(|path| {
            no_mistakes_rule_kernel::paths::normalize_path(path).starts_with(&absolute)
        });
        if exists {
            return Some(candidate_root);
        }
    }
    None
}

fn join_relative(base: &str, suffix: &str) -> String {
    if base.is_empty() || base == "." {
        suffix.to_string()
    } else {
        format!("{base}/{suffix}")
    }
}

pub(super) fn relative_string(root: &Path, path: &Path) -> String {
    no_mistakes_rule_kernel::paths::relative_slash_path(root, path)
}
