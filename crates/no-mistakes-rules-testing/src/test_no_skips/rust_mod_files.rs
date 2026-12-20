use std::collections::HashSet;
use std::path::{Path, PathBuf};
use syn::{Attribute, ItemMod};

pub(super) type ModuleFileLoader<'a> = &'a mut dyn FnMut(&Path) -> Option<Result<String, String>>;

pub(super) fn load_external_module(
    current_file: &Path,
    inline_mod_trail: &[String],
    module: &ItemMod,
    load_file: ModuleFileLoader<'_>,
    visited: &mut HashSet<PathBuf>,
) -> Result<Option<(PathBuf, syn::File)>, String> {
    for candidate in candidate_paths(current_file, inline_mod_trail, module) {
        let Some(outcome) = load_file(&candidate) else {
            continue;
        };
        let source = outcome
            .map_err(|err| format!("failed to read Rust module `{}`: {err}", module.ident))?;
        if !visited.insert(candidate.clone()) {
            return Ok(None);
        }
        let parsed = syn::parse_file(&source)
            .map_err(|err| format!("failed to parse Rust module `{}`: {err}", module.ident))?;
        return Ok(Some((candidate, parsed)));
    }
    Ok(None)
}

fn candidate_paths(
    current_file: &Path,
    inline_mod_trail: &[String],
    module: &ItemMod,
) -> Vec<PathBuf> {
    let Some(dir) = current_file.parent() else {
        return Vec::new();
    };
    if let Some(explicit) = explicit_mod_path(&module.attrs) {
        return vec![push_trail(dir.to_path_buf(), inline_mod_trail).join(explicit)];
    }
    let stem = current_file.file_stem().and_then(|s| s.to_str());
    let is_dir_root = matches!(stem, Some("mod" | "lib" | "main"));
    let mut bases = Vec::new();
    if let Some(stem) = stem.filter(|_| !is_dir_root) {
        bases.push(push_trail(dir.join(stem), inline_mod_trail));
    }
    bases.push(push_trail(dir.to_path_buf(), inline_mod_trail));

    let name = module.ident.to_string();
    let mut candidates = Vec::new();
    for base in bases {
        candidates.push(base.join(format!("{name}.rs")));
        candidates.push(base.join(&name).join("mod.rs"));
    }
    candidates
}

fn push_trail(mut base: PathBuf, trail: &[String]) -> PathBuf {
    for segment in trail {
        base.push(segment);
    }
    base
}

fn explicit_mod_path(attrs: &[Attribute]) -> Option<String> {
    attrs.iter().find_map(|attr| {
        if !attr.path().is_ident("path") {
            return None;
        }
        let nv = attr.meta.require_name_value().ok()?;
        let syn::Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Str(lit),
            ..
        }) = &nv.value
        else {
            return None;
        };
        Some(lit.value())
    })
}
