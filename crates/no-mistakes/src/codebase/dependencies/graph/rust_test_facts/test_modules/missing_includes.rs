use super::super::modules::Modules;
use super::super::owners::SharedIncludeRefs;
use super::super::syntax::IncludeDecl;
use super::super::{Edge, EdgeKind, NodeId, PathInterner};
use crate::codebase::ts_resolver::normalize_path;
use crate::fx::FxHashSet;
use std::path::{Path, PathBuf};

/// Emits canonical graph edges from Rust source files to missing
/// `include_str!`, `include_bytes!`, `include!`, and manifest-relative
/// fixture target paths so queries traverse `DepGraph` instead of keeping a
/// separate reverse map.
pub(super) fn emit(
    modules: &Modules<'_>,
    shared_includes: &[SharedIncludeRefs],
    all_files: &[PathBuf],
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let existing_files: FxHashSet<&Path> = all_files.iter().map(PathBuf::as_path).collect();
    let mut existing_dirs: FxHashSet<&Path> = FxHashSet::default();
    for file in all_files {
        for ancestor in file.ancestors().skip(1) {
            if !existing_dirs.insert(ancestor) {
                break;
            }
        }
    }
    let existing = (&existing_files, &existing_dirs);
    for (&file, (owner, parsed)) in &modules.inventory {
        emit_for_owners(
            file,
            std::slice::from_ref(owner),
            &parsed.fixture_refs,
            &parsed.includes,
            existing,
            edges,
            interner,
        );
    }
    for shared in shared_includes {
        let owners: Vec<&Path> = shared.owners.iter().map(PathBuf::as_path).collect();
        emit_for_owners(
            &shared.file,
            &owners,
            &shared.fixture_refs,
            &shared.includes,
            existing,
            edges,
            interner,
        );
    }
}

fn emit_for_owners(
    file: &Path,
    owners: &[&Path],
    fixture_refs: &[String],
    includes: &[IncludeDecl],
    (existing_files, existing_dirs): (&FxHashSet<&Path>, &FxHashSet<&Path>),
    edges: &mut Vec<Edge>,
    interner: &PathInterner,
) {
    let mut seen_resource: FxHashSet<PathBuf> = FxHashSet::default();
    let mut seen_include: FxHashSet<PathBuf> = FxHashSet::default();
    for &owner in owners {
        for spec in fixture_refs {
            let spec = spec.strip_prefix("computed:").unwrap_or(spec.as_str());
            let (base, rel) = if let Some(rest) = spec.strip_prefix("manifest:") {
                (owner, rest)
            } else if let Some(rest) = spec.strip_prefix("file:") {
                (file.parent().unwrap_or(file), rest)
            } else {
                continue;
            };
            let abs = normalize_path(&base.join(rel));
            if !existing_files.contains(abs.as_path())
                && !existing_dirs.contains(abs.as_path())
                && seen_resource.insert(abs.clone())
            {
                edges.push((
                    NodeId::file_in(interner, file),
                    NodeId::file_in(interner, abs.as_path()),
                    EdgeKind::Resource,
                ));
            }
        }
        for include in includes {
            let base = if include.manifest_relative {
                owner
            } else {
                file.parent().unwrap_or(file)
            };
            let abs = normalize_path(&base.join(&include.path));
            if !existing_files.contains(abs.as_path()) && seen_include.insert(abs.clone()) {
                edges.push((
                    NodeId::file_in(interner, file),
                    NodeId::file_in(interner, abs.as_path()),
                    EdgeKind::RustUse,
                ));
            }
        }
    }
}
