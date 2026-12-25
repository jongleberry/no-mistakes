use super::resolve_index::Module;
use super::types::{
    RustCallableDecl, RustFileInvocations, RustLocalBinding, RustLocalKind, RustUseBinding,
};
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;
use crate::fx::{fx_map, FxHashMap};
use std::path::{Path, PathBuf};

pub(super) enum RustDeclLookup<'a> {
    Found(&'a RustCallableDecl),
    Ambiguous(Vec<&'a RustCallableDecl>),
    NotFound,
}

pub(super) fn match_decl<'a>(
    parsed: &'a RustFileInvocations,
    mod_path: &[String],
    remaining: &[String],
) -> RustDeclLookup<'a> {
    let matches: Vec<&'a RustCallableDecl> = match remaining {
        [fn_name] => parsed
            .decls
            .iter()
            .filter(|d| {
                !d.is_local_fn
                    && d.mod_path == mod_path
                    && d.owner_type.is_none()
                    && d.name == *fn_name
            })
            .collect(),
        [ty_name, method_name] => parsed
            .decls
            .iter()
            .filter(|d| {
                !d.is_local_fn
                    && d.mod_path == mod_path
                    && d.owner_type.as_deref() == Some(ty_name.as_str())
                    && d.name == *method_name
            })
            .collect(),
        _ => return RustDeclLookup::NotFound,
    };
    match matches.as_slice() {
        [] => RustDeclLookup::NotFound,
        [only] => RustDeclLookup::Found(only),
        _ => RustDeclLookup::Ambiguous(matches),
    }
}

pub(super) fn lookup_local<'a>(
    parsed: &'a RustFileInvocations,
    index: &ScopedBindingIndex<'a, RustLocalBinding>,
    start_block: usize,
    name: &str,
    offset: usize,
) -> Option<&'a RustLocalBinding> {
    index.lookup(&parsed.block_parents, start_block, name, |b| {
        matches!(b.kind, RustLocalKind::LocalFn { .. }) || b.declared_at <= offset
    })
}

pub(super) fn lookup_use<'a>(
    parsed: &'a RustFileInvocations,
    index: &ScopedBindingIndex<'a, RustUseBinding>,
    mod_path: &[String],
    start_block: usize,
    alias: &str,
) -> Option<&'a RustUseBinding> {
    index.lookup(&parsed.block_parents, start_block, alias, |u| {
        u.mod_path == mod_path
    })
}

pub(super) fn is_external_crate_head(
    head: &str,
    parsed: Option<&RustFileInvocations>,
    mod_path: &[String],
) -> bool {
    if matches!(head, "std" | "core" | "alloc" | "proc_macro") {
        return true;
    }
    parsed.is_some_and(|p| {
        p.uses
            .iter()
            .any(|u| u.mod_path == mod_path && u.segments.first().map(String::as_str) == Some(head))
    })
}

/// Maps `(declaring file, inline mod path, child name)` to every resolved
/// module file in path order. `#[cfg]` alternatives under one name are kept.
pub(super) type ChildModMap = FxHashMap<(PathBuf, Vec<String>, String), Vec<PathBuf>>;
/// Maps a module file to every module that declares it, in path order. `mod
/// common;` in each test file gives `common` one parent per test crate.
pub(super) type ParentModMap = FxHashMap<PathBuf, Vec<Module>>;
/// Maps a file to the name and root file of every crate it is part of.
pub(super) type FileCrateMap = FxHashMap<PathBuf, Vec<(String, PathBuf)>>;

pub(super) fn build_mod_links(
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    target_roots: &FxHashMap<PathBuf, String>,
) -> (ChildModMap, ParentModMap) {
    let mut children: ChildModMap = fx_map();
    let mut parents: ParentModMap = fx_map();
    for (file, parsed) in files {
        let Some(dir) = file.parent() else { continue };
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let is_dir_root = target_roots.contains_key(file) || matches!(stem, "lib" | "main" | "mod");
        let base_dir = if is_dir_root {
            dir.to_path_buf()
        } else {
            dir.join(stem)
        };
        for ext in &parsed.external_mods {
            let mut sub_dir = base_dir.clone();
            for seg in &ext.mod_path {
                sub_dir.push(seg);
            }
            let target = if let Some(explicit) = ext.explicit_path.as_deref() {
                super::super::modules::explicit_mod_path(
                    file,
                    !ext.mod_path.is_empty(),
                    &sub_dir,
                    Path::new(explicit),
                )
                .filter(|p| files.contains_key(p))
            } else {
                let matched: Vec<PathBuf> = [
                    sub_dir.join(format!("{}.rs", ext.name)),
                    sub_dir.join(&ext.name).join("mod.rs"),
                ]
                .into_iter()
                .filter(|c| files.contains_key(c))
                .collect();
                match matched.as_slice() {
                    [only] => Some(only.clone()),
                    _ => None,
                }
            };
            if let Some(target) = target {
                children
                    .entry((file.clone(), ext.mod_path.clone(), ext.name.clone()))
                    .or_default()
                    .push(target.clone());
                let link = (file.clone(), ext.mod_path.clone());
                parents.entry(target).or_default().push(link);
            }
        }
    }
    for targets in children.values_mut() {
        targets.sort();
        targets.dedup();
    }
    for declaring in parents.values_mut() {
        declaring.sort();
        declaring.dedup();
    }
    (children, parents)
}

/// Shared head-of-path decision for a `use` binding, used by both the item
/// resolver (`resolve_path_inner`) and the type/module resolver
/// (`resolve_type_path`) so precedence rules live in one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum UseHeadDecision {
    /// Expand the head through the binding's segments.
    Expand,
    /// A local module or item of the same name takes precedence over a
    /// self-referential binding (`mod config; use config::config;`).
    PreferLocal,
    /// A top-level binding and a local item collide without a namespace rule
    /// to separate them.
    Collision,
}

pub(super) fn decide_use_head(
    binding: &RustUseBinding,
    head: &str,
    rest_non_empty: bool,
    has_local: bool,
) -> UseHeadDecision {
    let self_referential = binding.segments.first().map(String::as_str) == Some(head);
    if has_local && self_referential && rest_non_empty {
        return UseHeadDecision::PreferLocal;
    }
    if binding.block_id == 0 && has_local && !self_referential {
        return UseHeadDecision::Collision;
    }
    UseHeadDecision::Expand
}
