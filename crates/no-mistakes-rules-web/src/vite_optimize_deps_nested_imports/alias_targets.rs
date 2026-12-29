//! Filesystem resolution for local `imports` alias targets.

use super::closure::{entry_specifier, is_script_module, non_script_entry_target_exists};
use super::manifest::entry_path;
use no_mistakes_core::codebase::ts_resolver::{self, ImportResolver};
use std::path::{Path, PathBuf};

pub(super) fn resolve_script(
    dir: &Path,
    target: &str,
    resolver: &ImportResolver<'_>,
) -> Result<PathBuf, String> {
    let path = entry_path(dir, target);
    if !path.starts_with(dir) {
        return Err(format!("local target {target} escapes the package"));
    }
    if path.extension().is_some() && !is_script_module(&path) {
        return Err(format!("local target {target} is not a script module"));
    }
    let importer = dir.join("package.json");
    let specifier = entry_specifier(target);
    let Some(selected) = resolver.resolve(&specifier, &importer) else {
        return if non_script_entry_target_exists(&path) {
            Err(format!(
                "local target {target} does not resolve to a script module"
            ))
        } else {
            Err(format!("local target {target} cannot be resolved"))
        };
    };
    let target_path = ts_resolver::normalize_path(&selected);
    if target_path.starts_with(dir) && is_script_module(&target_path) {
        Ok(target_path)
    } else {
        Err(format!(
            "local target {target} does not resolve to a script module"
        ))
    }
}
