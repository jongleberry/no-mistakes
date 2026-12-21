use super::rust::RustFileFacts;
use no_mistakes_invocation::platform::path::normalize_os_path;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use syn::{Attribute, Item, UseTree, Visibility};

pub(super) type ModuleBindings = HashMap<String, Vec<(Vec<String>, bool)>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RustModuleLoadError {
    Read(String),
    Parse(String),
}

#[derive(Debug, Clone)]
pub(super) struct ExternalModDecl {
    pub(super) ident: String,
    pub(super) explicit_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct RustModuleFacts {
    pub(super) bindings: ModuleBindings,
    pub(super) inline_mods: Vec<(String, RustModuleFacts)>,
    pub(super) external_mods: Vec<ExternalModDecl>,
}

impl RustModuleFacts {
    pub(super) fn from_items(items: &[Item]) -> Self {
        let mut facts = Self::default();
        for item in items {
            match item {
                Item::Use(import) => {
                    let exported = !matches!(import.vis, Visibility::Inherited);
                    collect_use(&import.tree, &mut Vec::new(), exported, &mut facts.bindings);
                }
                Item::Mod(module) => {
                    let ident = module.ident.to_string();
                    if let Some((_, inner)) = &module.content {
                        facts.inline_mods.push((ident, Self::from_items(inner)));
                    } else {
                        facts.external_mods.push(ExternalModDecl {
                            ident,
                            explicit_path: explicit_mod_path(&module.attrs),
                        });
                    }
                }
                _ => {}
            }
        }
        facts
    }
}

fn collect_use(
    tree: &UseTree,
    path: &mut Vec<String>,
    exported: bool,
    bindings: &mut ModuleBindings,
) {
    match tree {
        UseTree::Path(part) => {
            path.push(part.ident.to_string());
            collect_use(&part.tree, path, exported, bindings);
            path.pop();
        }
        UseTree::Group(group) => {
            for child in &group.items {
                collect_use(child, path, exported, bindings);
            }
        }
        UseTree::Name(name) => {
            path.push(name.ident.to_string());
            bindings
                .entry(name.ident.to_string())
                .or_default()
                .push((path.clone(), exported));
            path.pop();
        }
        UseTree::Rename(rename) => {
            path.push(rename.ident.to_string());
            bindings
                .entry(rename.rename.to_string())
                .or_default()
                .push((path.clone(), exported));
            path.pop();
        }
        UseTree::Glob(_) => bindings
            .entry("*".into())
            .or_default()
            .push((path.clone(), exported)),
    }
}

pub type RustModuleLoadOutcome = Result<Arc<RustFileFacts>, RustModuleLoadError>;
pub type RustModuleFactsLoader<'a> = &'a mut dyn FnMut(&Path) -> Option<RustModuleLoadOutcome>;

pub(super) fn normalize_module_path(path: &Path) -> PathBuf {
    normalize_os_path(path)
}

pub(super) fn load_external_module(
    current_file: &Path,
    inline_mod_trail: &[String],
    module: &ExternalModDecl,
    load_facts: RustModuleFactsLoader<'_>,
    visited: &mut HashSet<PathBuf>,
) -> Result<Option<(PathBuf, Arc<RustFileFacts>)>, String> {
    for raw_candidate in candidate_paths(current_file, inline_mod_trail, module, visited.len() == 1)
    {
        let candidate = normalize_module_path(&raw_candidate);
        if visited.contains(&candidate) {
            return Ok(None);
        }
        let Some(outcome) = load_facts(&candidate) else {
            continue;
        };
        let facts = outcome.map_err(|err| match err {
            RustModuleLoadError::Read(msg) => {
                format!("failed to read Rust module `{}`: {msg}", module.ident)
            }
            RustModuleLoadError::Parse(msg) => {
                format!("failed to parse Rust module `{}`: {msg}", module.ident)
            }
        })?;
        visited.insert(candidate.clone());
        return Ok(Some((candidate, facts)));
    }
    Ok(None)
}

fn candidate_paths(
    current_file: &Path,
    inline_mod_trail: &[String],
    module: &ExternalModDecl,
    root_file: bool,
) -> Vec<PathBuf> {
    let Some(dir) = current_file.parent() else {
        return Vec::new();
    };
    if let Some(explicit) = &module.explicit_path {
        return vec![push_trail(dir.to_path_buf(), inline_mod_trail).join(explicit)];
    }
    let stem = current_file.file_stem().and_then(|s| s.to_str());
    // Cargo treats direct integration tests, examples, benches and binaries as crate roots.
    let cargo_root = root_file
        && matches!(
            dir.file_name().and_then(|s| s.to_str()),
            Some("tests" | "examples" | "benches" | "bin")
        );
    let mut bases = Vec::new();
    if let Some(stem) = stem.filter(|s| !cargo_root && !matches!(*s, "mod" | "lib" | "main")) {
        bases.push(push_trail(dir.join(stem), inline_mod_trail));
    }
    bases.push(push_trail(dir.to_path_buf(), inline_mod_trail));

    let name = &module.ident;
    bases
        .into_iter()
        .flat_map(|base| {
            [
                base.join(format!("{name}.rs")),
                base.join(name).join("mod.rs"),
            ]
        })
        .collect()
}

fn push_trail(mut base: PathBuf, trail: &[String]) -> PathBuf {
    for segment in trail {
        base.push(segment);
    }
    base
}

pub(super) fn explicit_mod_path(attrs: &[Attribute]) -> Option<String> {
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
