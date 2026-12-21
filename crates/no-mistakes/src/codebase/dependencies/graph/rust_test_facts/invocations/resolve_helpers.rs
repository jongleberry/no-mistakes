use super::types::{
    RustCallableDecl, RustFileInvocations, RustLocalBinding, RustLocalKind, RustUseBinding,
};
use crate::codebase::ts_source::SourceStore;
use crate::fx::{fx_map, FxHashMap};
use std::path::{Path, PathBuf};

pub(super) fn match_decl<'a>(
    parsed: &'a RustFileInvocations,
    mod_path: &[String],
    remaining: &[String],
) -> Option<&'a RustCallableDecl> {
    match remaining {
        [fn_name] => parsed
            .decls
            .iter()
            .find(|d| d.mod_path == mod_path && d.owner_type.is_none() && d.name == *fn_name),
        [ty_name, method_name] => parsed.decls.iter().find(|d| {
            d.mod_path == mod_path
                && d.owner_type.as_deref() == Some(ty_name.as_str())
                && d.name == *method_name
        }),
        _ => None,
    }
}

pub(super) fn lookup_local<'a>(
    parsed: &'a RustFileInvocations,
    start_block: usize,
    name: &str,
    offset: usize,
) -> Option<&'a RustLocalBinding> {
    let mut block = Some(start_block);
    while let Some(id) = block {
        if let Some(found) = parsed.locals.iter().rev().find(|b| {
            b.block_id == id
                && b.name == name
                && (matches!(b.kind, RustLocalKind::LocalFn { .. }) || b.declared_at <= offset)
        }) {
            return Some(found);
        }
        block = parsed.block_parents.get(id).copied().flatten();
    }
    None
}

pub(super) fn lookup_use<'a>(
    parsed: &'a RustFileInvocations,
    mod_path: &[String],
    start_block: usize,
    alias: &str,
) -> Option<&'a RustUseBinding> {
    let mut block = Some(start_block);
    while let Some(id) = block {
        if let Some(found) =
            parsed.uses.iter().rev().find(|u| {
                !u.is_glob && u.block_id == id && u.mod_path == mod_path && u.alias == alias
            })
        {
            return Some(found);
        }
        block = parsed.block_parents.get(id).copied().flatten();
    }
    None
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
pub(super) type ParentModMap = FxHashMap<PathBuf, (PathBuf, Vec<String>)>;

pub(super) fn build_mod_links(
    files: &FxHashMap<PathBuf, RustFileInvocations>,
) -> (ChildModMap, ParentModMap) {
    let mut children = fx_map();
    let mut parents = fx_map();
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
                parents.insert(target, (file.clone(), mod_path.clone()));
            }
        }
    }
    (children, parents)
}

pub(super) fn index_crates(
    package_roots: &[PathBuf],
    files: &FxHashMap<PathBuf, RustFileInvocations>,
    sources: &SourceStore,
) -> (
    FxHashMap<String, PathBuf>,
    FxHashMap<PathBuf, (String, PathBuf)>,
) {
    let mut crate_roots = fx_map();
    let mut file_crate = fx_map();
    let mut sorted_roots: Vec<&PathBuf> = package_roots.iter().collect();
    sorted_roots.sort_by_key(|p| std::cmp::Reverse(p.components().count()));
    let mut pkg_meta: Vec<(PathBuf, String, Option<PathBuf>)> = Vec::new();
    for pkg_root in sorted_roots {
        let crate_name = read_cargo_crate_name(pkg_root, sources).unwrap_or_else(|| {
            pkg_root
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("crate")
                .replace('-', "_")
        });
        let lib = pkg_root.join("src").join("lib.rs");
        let main = pkg_root.join("src").join("main.rs");
        let root_file = if files.contains_key(&lib) {
            Some(lib)
        } else if files.contains_key(&main) {
            Some(main)
        } else {
            None
        };
        if let Some(ref rf) = root_file {
            crate_roots
                .entry(crate_name.clone())
                .or_insert_with(|| rf.clone());
        }
        pkg_meta.push((pkg_root.clone(), crate_name, root_file));
    }
    for file in files.keys() {
        if let Some((_, name, Some(rf))) = pkg_meta.iter().find(|(r, _, _)| file.starts_with(r)) {
            file_crate.insert(file.clone(), (name.clone(), rf.clone()));
        }
    }
    (crate_roots, file_crate)
}

fn read_cargo_crate_name(pkg_root: &Path, sources: &SourceStore) -> Option<String> {
    let manifest_path = pkg_root.join("Cargo.toml");
    let text = sources.read_path(&manifest_path).ok()?;
    let value: toml::Value = toml::from_str(&text).ok()?;
    let lib_name = value
        .get("lib")
        .and_then(|l| l.get("name"))
        .and_then(toml::Value::as_str);
    let pkg_name = value
        .get("package")
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str);
    lib_name.or(pkg_name).map(|name| name.replace('-', "_"))
}
