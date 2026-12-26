pub mod check;
pub mod glob;
pub mod run;
pub mod run_with_facts;
mod targets;
pub mod usages;
pub use check::{run_check, run_check_with_tsconfig};
pub use run::{run_analyze, run_analyze_with_tsconfig};
pub use usages::{run_usages, run_usages_with_tsconfig, UsagesInclude};

use crate::react_traits::report::types::FileConfig;
use anyhow::Result;
use no_mistakes_invocation::{resolve_cli_target_os_path, RepoPath};
use std::path::{Path, PathBuf};

pub(super) fn resolve_frontend_root(root: &Path, file_config: &FileConfig) -> Result<PathBuf> {
    let raw = file_config.frontend_root.as_deref().unwrap_or("app");
    let frontend_root = RepoPath::resolve_os_path(root, raw);
    if !frontend_root.exists() {
        anyhow::bail!("frontend root not found: {}", frontend_root.display());
    }
    Ok(frontend_root)
}

pub(super) fn resolve_existing_target(root: &Path, path_part: &str) -> Result<PathBuf> {
    let candidate = resolve_cli_target_os_path(root, path_part);
    if !candidate.exists() {
        anyhow::bail!("target file not found: {}", candidate.display());
    }
    Ok(candidate)
}
