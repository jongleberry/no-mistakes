//! Filesystem resolution for local `imports` alias targets.

use super::closure::{entry_specifier, is_script_module, non_script_entry_target_exists};
use super::manifest::entry_path;
use no_mistakes_core::codebase::ts_resolver::{self, ImportResolver};
use std::path::{Path, PathBuf};

pub(super) fn resolve_local(
    dir: &Path,
    target: &str,
    resolver: &ImportResolver<'_>,
) -> Result<Option<PathBuf>, String> {
    let path = entry_path(dir, target);
    if !path.starts_with(dir) {
        return Err(format!("local target {target} escapes the package"));
    }
    if path.extension().is_some() && !is_script_module(&path) {
        return if path.is_file() {
            Ok(None)
        } else {
            Err(format!("local target {target} cannot be resolved"))
        };
    }
    let importer = dir.join("package.json");
    let specifier = entry_specifier(target);
    let Some(selected) = resolver.resolve(&specifier, &importer) else {
        return if path.extension().is_none()
            && (non_script_entry_target_exists(&path) || path.is_file())
        {
            Ok(None)
        } else {
            Err(format!("local target {target} cannot be resolved"))
        };
    };
    let target_path = ts_resolver::normalize_path(&selected);
    if !target_path.starts_with(dir) {
        Err(format!("local target {target} escapes the package"))
    } else if is_script_module(&target_path) {
        Ok(Some(target_path))
    } else {
        Ok(None)
    }
}
