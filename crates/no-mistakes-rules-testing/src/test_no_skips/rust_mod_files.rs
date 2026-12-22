use super::rust::RustFileFacts;
use super::rust_children::ModuleStep;
use super::rust_mod_paths::candidate_paths;
use no_mistakes_invocation::platform::path::normalize_os_path;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use syn::{Attribute, Item, UseTree, Visibility};

pub(super) type ModuleBindings = HashMap<String, Vec<(Vec<String>, bool)>>;

#[derive(Debug, Clone, Default)]
pub(super) struct ModuleScope {
    pub(super) children: HashMap<String, Vec<usize>>,
    pub(super) bindings: ModuleBindings,
    pub(super) globs: Vec<(Vec<String>, bool)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RustModuleLoadError {
    Read(String),
    Parse(String),
}

#[derive(Debug, Clone)]
pub(super) struct ExternalModDecl {
    pub(super) item: usize,
    pub(super) ident: String,
    pub(super) explicit_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(super) struct RustModuleFacts {
    pub(super) scope: ModuleScope,
    pub(super) inline_mods: Vec<(ModuleStep, RustModuleFacts)>,
    pub(super) external_mods: Vec<ExternalModDecl>,
}

pub(super) struct LoadedExternalModule {
    pub(super) path: PathBuf,
    pub(super) facts: Arc<RustFileFacts>,
    pub(super) is_dir_root: bool,
}

impl RustModuleFacts {
    pub(super) fn from_items(items: &[Item]) -> Self {
        let mut facts = Self::default();
        for (position, item) in items.iter().enumerate() {
            match item {
                Item::Use(import) => {
                    let exported = !matches!(import.vis, Visibility::Inherited);
                    collect_use(&import.tree, &mut Vec::new(), exported, &mut facts.scope);
                }
                Item::Mod(module) => {
                    let ident = module.ident.to_string();
                    facts
                        .scope
                        .children
                        .entry(ident.clone())
                        .or_default()
                        .push(position);
                    if let Some((_, inner)) = &module.content {
                        facts
                            .inline_mods
                            .push((ModuleStep::new(ident, position), Self::from_items(inner)));
                    } else {
                        facts.external_mods.push(ExternalModDecl {
                            item: position,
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

fn collect_use(tree: &UseTree, path: &mut Vec<String>, exported: bool, scope: &mut ModuleScope) {
    match tree {
        UseTree::Path(part) => {
            path.push(part.ident.to_string());
            collect_use(&part.tree, path, exported, scope);
            path.pop();
        }
        UseTree::Group(group) => {
            for child in &group.items {
                collect_use(child, path, exported, scope);
            }
        }
        UseTree::Name(name) => {
            path.push(name.ident.to_string());
            scope
                .bindings
                .entry(name.ident.to_string())
                .or_default()
                .push((path.clone(), exported));
            path.pop();
        }
        UseTree::Rename(rename) => {
            path.push(rename.ident.to_string());
            scope
                .bindings
                .entry(rename.rename.to_string())
                .or_default()
                .push((path.clone(), exported));
            path.pop();
        }
        UseTree::Glob(_) => {
            if !path.is_empty() {
                scope.globs.push((path.clone(), exported));
            }
        }
    }
}

pub type RustModuleLoadOutcome = Result<Arc<RustFileFacts>, RustModuleLoadError>;
pub type RustModuleFactsLoader<'a> = &'a mut dyn FnMut(&Path) -> Option<RustModuleLoadOutcome>;

pub(super) fn normalize_module_path(path: &Path) -> PathBuf {
    normalize_os_path(path)
}

pub(super) struct LoadContext<'a> {
    pub(super) current_file: &'a Path,
    pub(super) inline_mod_trail: &'a [String],
    pub(super) allow_root_fallback: bool,
    pub(super) is_dir_root_file: bool,
}

pub(super) fn load_external_module(
    ctx: &LoadContext<'_>,
    module: &ExternalModDecl,
    load_facts: RustModuleFactsLoader<'_>,
    active_files: &HashSet<PathBuf>,
) -> Result<Option<LoadedExternalModule>, String> {
    let candidates = candidate_paths(
        ctx.current_file,
        ctx.inline_mod_trail,
        module,
        ctx.allow_root_fallback,
        ctx.is_dir_root_file,
    );
    for (raw_candidate, is_dir_root) in candidates {
        let candidate = normalize_module_path(&raw_candidate);
        if active_files.contains(&candidate) {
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
        return Ok(Some(LoadedExternalModule {
            path: candidate,
            facts,
            is_dir_root,
        }));
    }
    Ok(None)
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
