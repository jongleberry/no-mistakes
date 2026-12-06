pub mod check;
pub mod glob;
pub mod run;
pub mod run_with_facts;
pub mod usages;
pub use check::run_check;
pub use run::run_analyze;
pub use usages::{run_usages, UsagesInclude};

use crate::react_traits::report::types::FileConfig;
use anyhow::Result;
use no_mistakes_invocation::RepoPath;
use std::path::{Path, PathBuf};

pub(super) fn resolve_under_root(root: &Path, raw: &str) -> Option<PathBuf> {
    if let Ok(repo_path) = RepoPath::from_root_or_relative(root, raw) {
        return Some(repo_path.to_os_path(root));
    }
    RepoPath::is_portably_absolute(raw).then(|| PathBuf::from(raw))
}

pub(super) fn resolve_frontend_root(root: &Path, file_config: &FileConfig) -> Result<PathBuf> {
    let raw = file_config.frontend_root.as_deref().unwrap_or("app");
    let Some(frontend_root) = resolve_under_root(root, raw) else {
        anyhow::bail!("frontend root escapes repository root: {raw}");
    };
    if !frontend_root.exists() {
        anyhow::bail!("frontend root not found: {}", frontend_root.display());
    }
    Ok(frontend_root)
}

pub(super) fn resolve_existing_target(root: &Path, path_part: &str) -> Result<PathBuf> {
    let Some(candidate) = resolve_under_root(root, path_part) else {
        anyhow::bail!("target file not found: {path_part}");
    };
    if !candidate.exists() {
        anyhow::bail!("target file not found: {}", candidate.display());
    }
    Ok(candidate)
}
