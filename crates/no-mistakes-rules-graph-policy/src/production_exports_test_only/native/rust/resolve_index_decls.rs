use super::parse::ParsedRustFile;
use super::parse_bindings::RustNs;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::extend_mod;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// `is_root`: a crate root's `mod x;` files sit beside it, a child module's under its own directory.
pub(super) fn resolve_mod_file(
    parent_file: &Path,
    is_root: bool,
    inline: &[String],
    name: &str,
    path_attr: Option<&str>,
    parsed: &BTreeMap<PathBuf, ParsedRustFile>,
) -> Option<PathBuf> {
    let dir = parent_file.parent()?;
    let stem = parent_file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    let mut base = if is_root || stem == "mod" {
        dir.to_path_buf()
    } else {
        dir.join(stem)
    };
    base.extend(inline);
    if let Some(attr) = path_attr {
        let from = if inline.is_empty() { dir } else { &base };
        let candidate = normalize_path(&from.join(attr));
        return parsed.contains_key(&candidate).then_some(candidate);
    }
    [
        base.join(format!("{name}.rs")),
        base.join(name).join("mod.rs"),
    ]
    .into_iter()
    .map(|p| normalize_path(&p))
    .find(|p| parsed.contains_key(p))
}

fn index_module_bindings(
    idx: &mut ModIndex,
    base_mod: &ModKey,
    pf: &ParsedRustFile,
    file_cfg: bool,
) {
    for (path, vis) in &pf.module_vis {
        let child = extend_mod(base_mod, path);
        idx.known_mods.insert(child.clone());
        idx.module_vis.entry(child).or_default().push(vis.clone());
    }
    for binding in &pf.item_bindings {
        if binding.in_cfg_test || !binding.scope.is_empty() || !binding.ns.contains(RustNs::TYPE) {
            continue;
        }
        let module = extend_mod(base_mod, &binding.mod_path);
        if binding.is_cfg_gated || file_cfg {
            idx.conditional_modules
                .insert(extend_mod(&module, std::slice::from_ref(&binding.name)));
        } else {
            idx.unconditional_types.insert(DeclKey {
                module,
                name: binding.name.clone(),
            });
        }
    }
}

pub(super) fn index_declarations(idx: &mut ModIndex, parsed: &BTreeMap<PathBuf, ParsedRustFile>) {
    for (file, pf) in parsed {
        for (base_mod, file_test, file_cfg) in idx.file_mod.get(file).cloned().unwrap_or_default() {
            if file_test {
                continue;
            }
            index_module_bindings(idx, &base_mod, pf, file_cfg);
            for decl in &pf.decls {
                let m = extend_mod(&base_mod, &decl.mod_path);
                idx.known_mods.insert(m.clone());
                let dk = DeclKey {
                    module: m.clone(),
                    name: decl.name.clone(),
                };
                let mut d = decl.clone();
                if file_cfg {
                    d.is_cfg_gated = true;
                }
                idx.decls.insert(dk.clone(), (file.clone(), d));
                idx.decls_by_mod.entry(m).or_default().push(dk);
            }
            for u in &pf.uses {
                idx.known_mods.insert(extend_mod(&base_mod, &u.mod_path));
            }
        }
    }
}
