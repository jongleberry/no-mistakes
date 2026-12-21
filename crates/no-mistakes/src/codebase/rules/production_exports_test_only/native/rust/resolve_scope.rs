use super::parse::{ParsedRustFile, RustIdentRef};
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::{
    collect_module_exports, extend_mod, is_local_or_ws_path, resolve_item_path, resolve_mod_path,
    ScopedMap,
};
use super::resolve_vis::can_see;
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone)]
pub(super) enum ExplicitBinding {
    Decl(DeclKey),
    ShadowOnly,
}

pub(super) enum IdentResolution {
    SameModuleDecl(DeclKey),
    ImportedDecl(DeclKey),
}

type GlobLevel = Vec<(bool, HashMap<String, Vec<DeclKey>>)>;

#[derive(Default)]
pub(super) struct FileScopes {
    pub(super) prod_explicit: ScopedMap<ExplicitBinding>,
    pub(super) test_explicit: ScopedMap<ExplicitBinding>,
    pub(super) prod_mod_aliases: ScopedMap<ModKey>,
    pub(super) test_mod_aliases: ScopedMap<ModKey>,
    globs: HashMap<(Vec<String>, Vec<usize>), GlobLevel>,
}

impl FileScopes {
    pub(super) fn build(
        ws: &OrdinaryWorkspace,
        idx: &mut ModIndex,
        file: &Path,
        pf: &ParsedRustFile,
        base_mod: &ModKey,
        file_is_test: bool,
        mut on_use: impl FnMut(&DeclKey, &ModKey, bool, &ModIndex),
    ) -> Self {
        let mut scopes = Self::default();
        for b in &pf.item_bindings {
            let is_test = file_is_test || b.in_cfg_test;
            let key = (b.mod_path.clone(), b.scope.clone(), b.name.clone());
            let map = if is_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
            map.entry(key).or_insert(ExplicitBinding::ShadowOnly);
        }
        for u in &pf.uses {
            let is_test = file_is_test || u.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &u.mod_path);
            if u.is_glob {
                if let Some(target_mod) = resolve_mod_path(&cur_mod, &u.segments, ws, idx) {
                    let mut by_name: HashMap<String, Vec<DeclKey>> = HashMap::new();
                    for (spelling, decl_key) in collect_module_exports(&target_mod, idx) {
                        by_name.entry(spelling).or_default().push(decl_key);
                    }
                    scopes
                        .globs
                        .entry((u.mod_path.clone(), u.scope.clone()))
                        .or_default()
                        .push((is_test, by_name));
                } else if !u.is_reexport && !is_test && is_local_or_ws_path(&cur_mod, &u.segments, ws) {
                    idx.unanalyzable.push((
                        file.to_path_buf(),
                        u.line,
                        format!("unresolved Rust glob import `{}::*`", u.segments.join("::")),
                    ));
                    idx.broken_crates.insert(base_mod.crate_dir.clone());
                }
                continue;
            }
            let local = u
                .alias
                .clone()
                .or_else(|| u.segments.last().cloned())
                .unwrap_or_default();
            if local == "_" {
                if !u.is_reexport {
                    if let Some(decl_key) = resolve_item_path(&cur_mod, &u.segments, ws, idx) {
                        on_use(&decl_key, &cur_mod, is_test, idx);
                    }
                }
                continue;
            }
            let scope_key = (u.mod_path.clone(), u.scope.clone(), local);
            if let Some(decl_key) = resolve_item_path(&cur_mod, &u.segments, ws, idx) {
                if !u.is_reexport {
                    on_use(&decl_key, &cur_mod, is_test, idx);
                }
                let map = if is_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
                map.insert(scope_key, ExplicitBinding::Decl(decl_key));
            } else if let Some(target_mod) = resolve_mod_path(&cur_mod, &u.segments, ws, idx) {
                let mod_map = if is_test { &mut scopes.test_mod_aliases } else { &mut scopes.prod_mod_aliases };
                mod_map.insert(scope_key.clone(), target_mod);
                let map = if is_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
                map.entry(scope_key).or_insert(ExplicitBinding::ShadowOnly);
            } else {
                let map = if is_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
                map.entry(scope_key).or_insert(ExplicitBinding::ShadowOnly);
            }
        }
        scopes
    }

    pub(super) fn resolve_ident(
        &self,
        iref: &RustIdentRef,
        cur_mod: &ModKey,
        is_test: bool,
        idx: &ModIndex,
    ) -> Option<IdentResolution> {
        if iref.shadowed_by_local {
            return None;
        }
        for len in (0..=iref.scope.len()).rev() {
            let scope_prefix = iref.scope[..len].to_vec();
            let key = (iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone());
            if is_test {
                if let Some(binding) = self.test_explicit.get(&key) {
                    return match binding {
                        ExplicitBinding::Decl(dk) => Some(IdentResolution::ImportedDecl(dk.clone())),
                        ExplicitBinding::ShadowOnly => None,
                    };
                }
            }
            if len == 0 {
                let same_mod_key = DeclKey { module: cur_mod.clone(), name: iref.name.clone() };
                if idx.decls.contains_key(&same_mod_key) {
                    return Some(IdentResolution::SameModuleDecl(same_mod_key));
                }
            }
            if let Some(binding) = self.prod_explicit.get(&key) {
                return match binding {
                    ExplicitBinding::Decl(dk) => Some(IdentResolution::ImportedDecl(dk.clone())),
                    ExplicitBinding::ShadowOnly => None,
                };
            }
            if let Some(level_globs) = self.globs.get(&(iref.mod_path.clone(), scope_prefix)) {
                let mut matched: HashSet<&DeclKey> = HashSet::new();
                for (glob_is_test, exports) in level_globs {
                    if *glob_is_test && !is_test {
                        continue;
                    }
                    if let Some(decls) = exports.get(&iref.name) {
                        for dk in decls {
                            if idx.decls.get(dk).is_some_and(|(_, d)| can_see(cur_mod, &dk.module, &d.vis)) {
                                matched.insert(dk);
                            }
                        }
                    }
                }
                if matched.len() == 1 {
                    let dk = matched.into_iter().next().expect("single glob match");
                    return Some(IdentResolution::ImportedDecl(dk.clone()));
                }
                if matched.len() > 1 {
                    return None;
                }
            }
        }
        None
    }
}
