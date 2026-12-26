use super::super::modules::Modules;
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::{fx_map, FxHashMap, FxHashSet, PathSet};
use std::path::{Path, PathBuf};

/// Maps missing static `include_str!`, `include_bytes!`, and `include!` target
/// paths to the Rust source files that still reference them.
pub(super) fn collect(modules: &Modules<'_>, all_files: &[PathBuf]) -> FxHashMap<PathBuf, PathSet> {
    let mut missing: FxHashMap<PathBuf, PathSet> = fx_map();
    let existing_files: FxHashSet<&Path> = all_files.iter().map(PathBuf::as_path).collect();
    let mut existing_dirs: FxHashSet<&Path> = FxHashSet::default();
    for file in all_files {
        for ancestor in file.ancestors().skip(1) {
            if !existing_dirs.insert(ancestor) {
                break;
            }
        }
    }
    for (&file, (owner, parsed)) in &modules.inventory {
        for spec in &parsed.fixture_refs {
            let spec = spec.strip_prefix("computed:").unwrap_or(spec.as_str());
            let (base, rel) = if let Some(rest) = spec.strip_prefix("manifest:") {
                (*owner, rest)
            } else if let Some(rest) = spec.strip_prefix("file:") {
                (file.parent().unwrap_or(file), rest)
            } else {
                continue;
            };
            let abs = normalize_path(&base.join(rel));
            if !existing_files.contains(abs.as_path()) && !existing_dirs.contains(abs.as_path()) {
                missing.entry(abs).or_default().insert(file.to_path_buf());
            }
        }
        for include in &parsed.includes {
            let base = if include.manifest_relative {
                *owner
            } else {
                file.parent().unwrap_or(file)
            };
            let abs = normalize_path(&base.join(&include.path));
            if !existing_files.contains(abs.as_path()) {
                missing.entry(abs).or_default().insert(file.to_path_buf());
            }
        }
    }
    missing
}
