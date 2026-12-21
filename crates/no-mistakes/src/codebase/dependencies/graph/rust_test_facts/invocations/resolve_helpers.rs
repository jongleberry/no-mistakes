use super::types::{
    RustCallableDecl, RustFileInvocations, RustLocalBinding, RustLocalKind, RustUseBinding,
};
use crate::codebase::lang_frontends::native_syntax_gaps::ScopedBindingIndex;
use crate::fx::{fx_map, FxHashMap};
use std::path::PathBuf;

pub(super) fn match_decl<'a>(
    parsed: &'a RustFileInvocations,
    mod_path: &[String],
    remaining: &[String],
) -> Option<&'a RustCallableDecl> {
    match remaining {
        [fn_name] => parsed.decls.iter().find(|d| {
            !d.is_local_fn && d.mod_path == mod_path && d.owner_type.is_none() && d.name == *fn_name
        }),
        [ty_name, method_name] => parsed.decls.iter().find(|d| {
            !d.is_local_fn
                && d.mod_path == mod_path
                && d.owner_type.as_deref() == Some(ty_name.as_str())
                && d.name == *method_name
        }),
        _ => None,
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

pub(super) type ChildModMap = FxHashMap<(PathBuf, Vec<String>, String), PathBuf>;
/// Maps a child module file to `Some((parent_file, parent_mod_path))` if declared
/// by a single parent, or `None` if ambiguously declared by multiple parents.
pub(super) type ParentModMap = FxHashMap<PathBuf, Option<(PathBuf, Vec<String>)>>;

pub(super) fn build_mod_links(
    files: &FxHashMap<PathBuf, RustFileInvocations>,
) -> (ChildModMap, ParentModMap) {
    let mut children = fx_map();
    let mut parents: ParentModMap = fx_map();
    for (file, parsed) in files {
        let Some(dir) = file.parent() else { continue };
        let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let base_dir = if matches!(stem, "lib" | "main" | "mod") {
            dir.to_path_buf()
        } else {
            dir.join(stem)
        };
        for (mod_path, mod_name) in &parsed.external_mods {
            let mut sub_dir = base_dir.clone();
            for seg in mod_path {
                sub_dir.push(seg);
            }
            let candidates = [
                sub_dir.join(format!("{mod_name}.rs")),
                sub_dir.join(mod_name).join("mod.rs"),
            ];
            if let Some(target) = candidates.into_iter().find(|c| files.contains_key(c)) {
                children.insert(
                    (file.clone(), mod_path.clone(), mod_name.clone()),
                    target.clone(),
                );
                let link = (file.clone(), mod_path.clone());
                match parents.get_mut(&target) {
                    None => {
                        parents.insert(target, Some(link));
                    }
                    Some(existing) if existing.as_ref() != Some(&link) => {
                        *existing = None;
                    }
                    _ => {}
                }
            }
        }
    }
    (children, parents)
}
