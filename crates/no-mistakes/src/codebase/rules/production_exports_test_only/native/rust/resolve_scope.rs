use super::parse::{ParsedRustFile, RustIdentRef};
use super::parse_bindings::{LocalShadow, RustNs};
use super::resolve_exports::{module_exports, ModuleExports};
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::{extend_mod, is_local_or_ws_path, resolve_item_path, resolve_mod_path, ScopedMap};
use super::resolve_vis::can_see;
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone)]
pub(super) enum ExplicitBinding {
    Decl(DeclKey),
    ShadowOnly { is_pat_value: bool },
}

pub(super) enum IdentResolution {
    SameModuleDecl(DeclKey),
    ImportedDecl(DeclKey),
}

pub(super) type NsScopedMap = HashMap<(Vec<String>, Vec<usize>, String, RustNs), ExplicitBinding>;
pub(super) type GlobLevel = Vec<(bool, ModuleExports)>;

#[derive(Default)]
pub(super) struct FileScopes {
    pub(super) prod_explicit: NsScopedMap,
    pub(super) test_explicit: NsScopedMap,
    pub(super) external_uses: HashSet<(Vec<String>, Vec<usize>, String)>,
    pub(super) unresolved_globs: HashSet<(Vec<String>, Vec<usize>)>,
    pub(super) prod_mod_aliases: ScopedMap<ModKey>,
    pub(super) test_mod_aliases: ScopedMap<ModKey>,
    pub(super) globs: HashMap<(Vec<String>, Vec<usize>), GlobLevel>,
}

fn insert_ns_binding(
    map: &mut NsScopedMap,
    loc: (&[String], &[usize], &str),
    ns: RustNs,
    binding: ExplicitBinding,
    overwrite: bool,
) {
    for bit in [RustNs::TYPE, RustNs::VALUE] {
        if ns.contains(bit) {
            let key = (loc.0.to_vec(), loc.1.to_vec(), loc.2.to_owned(), bit);
            if overwrite { map.insert(key, binding.clone()); } else { map.entry(key).or_insert_with(|| binding.clone()); }
        }
    }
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
            let map = if file_is_test || b.in_cfg_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
            let binding = ExplicitBinding::ShadowOnly { is_pat_value: b.is_pat_value };
            insert_ns_binding(map, (&b.mod_path, &b.scope, &b.name), b.ns, binding, false);
        }
        for u in &pf.uses {
            let is_test = file_is_test || u.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &u.mod_path);
            if u.is_glob {
                if let Some(target_mod) = resolve_mod_path(&cur_mod, &u.segments, ws, idx) {
                    let exports = module_exports(&target_mod, idx);
                    scopes.globs.entry((u.mod_path.clone(), u.scope.clone())).or_default().push((is_test, exports));
                } else {
                    scopes.unresolved_globs.insert((u.mod_path.clone(), u.scope.clone()));
                    if !u.is_reexport && !is_test && is_local_or_ws_path(&cur_mod, &u.segments, ws) {
                        idx.unanalyzable.push((
                            file.to_path_buf(),
                            u.line,
                            format!("unresolved Rust glob import `{}::*`", u.segments.join("::")),
                        ));
                        idx.broken_crates.insert(base_mod.crate_dir.clone());
                    }
                }
                continue;
            }
            let local = u.alias.clone().or_else(|| u.segments.last().cloned()).unwrap_or_default();
            if local == "_" {
                if !u.is_reexport {
                    if let Some(decl_key) = resolve_item_path(&cur_mod, &u.segments, ws, idx) {
                        on_use(&decl_key, &cur_mod, is_test, idx);
                    }
                }
                continue;
            }
            let mut resolved_any = false;
            if let Some(decl_key) = resolve_item_path(&cur_mod, &u.segments, ws, idx) {
                resolved_any = true;
                if !u.is_reexport { on_use(&decl_key, &cur_mod, is_test, idx); }
                let ns = idx.decls.get(&decl_key).map_or(RustNs::NONE, |(_, d)| d.ns);
                let map = if is_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
                insert_ns_binding(map, (&u.mod_path, &u.scope, &local), ns, ExplicitBinding::Decl(decl_key), true);
            }
            if let Some(target_mod) = resolve_mod_path(&cur_mod, &u.segments, ws, idx) {
                resolved_any = true;
                let mod_map = if is_test { &mut scopes.test_mod_aliases } else { &mut scopes.prod_mod_aliases };
                mod_map.insert((u.mod_path.clone(), u.scope.clone(), local.clone()), target_mod);
                let map = if is_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
                let binding = ExplicitBinding::ShadowOnly { is_pat_value: false };
                insert_ns_binding(map, (&u.mod_path, &u.scope, &local), RustNs::TYPE, binding, false);
            }
            if !resolved_any {
                scopes.external_uses.insert((u.mod_path.clone(), u.scope.clone(), local));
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
    ) -> Vec<IdentResolution> {
        if iref.is_pat_ident {
            return self.resolve_pat_ident(iref, cur_mod, is_test, idx);
        }
        let mut active_ns = iref.ns.unwrap_or(RustNs::BOTH);
        let shadowed = match iref.local_shadow {
            LocalShadow::None => false,
            LocalShadow::Definite => true,
            LocalShadow::PlainPat => !self.may_be_pat_value_in_scope(iref, cur_mod, is_test, idx),
        };
        if shadowed {
            active_ns = active_ns.without(RustNs::VALUE);
        }
        let mut out = Vec::new();
        for ns in [RustNs::TYPE, RustNs::VALUE] {
            if active_ns.contains(ns) {
                out.extend(self.resolve_ident_in_ns(iref, cur_mod, is_test, ns, idx));
            }
        }
        out
    }

    fn resolve_ident_in_ns(
        &self,
        iref: &RustIdentRef,
        cur_mod: &ModKey,
        is_test: bool,
        ns: RustNs,
        idx: &ModIndex,
    ) -> Vec<IdentResolution> {
        for len in (0..=iref.scope.len()).rev() {
            let scope_prefix = iref.scope[..len].to_vec();
            let key = (iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone(), ns);
            if is_test {
                if let Some(binding) = self.test_explicit.get(&key) {
                    return match binding {
                        ExplicitBinding::Decl(dk) => vec![IdentResolution::ImportedDecl(dk.clone())],
                        ExplicitBinding::ShadowOnly { .. } => Vec::new(),
                    };
                }
            }
            if len == 0 {
                let same_mod_key = DeclKey { module: cur_mod.clone(), name: iref.name.clone() };
                if idx.decls.get(&same_mod_key).is_some_and(|(_, d)| d.ns.intersects(ns)) {
                    return vec![IdentResolution::SameModuleDecl(same_mod_key)];
                }
            }
            if let Some(binding) = self.prod_explicit.get(&key) {
                return match binding {
                    ExplicitBinding::Decl(dk) => vec![IdentResolution::ImportedDecl(dk.clone())],
                    ExplicitBinding::ShadowOnly { .. } => Vec::new(),
                };
            }
            if is_test && self.external_uses.contains(&(iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone())) {
                return Vec::new();
            }
            if let Some(level_globs) = self.globs.get(&(iref.mod_path.clone(), scope_prefix)) {
                let ns_key = (iref.name.clone(), ns);
                let mut matched = Vec::new();
                let mut seen: HashSet<&DeclKey> = HashSet::new();
                for (glob_is_test, exports) in level_globs {
                    if *glob_is_test && !is_test { continue; }
                    if is_test && exports.external_names.contains(&iref.name) && !exports.direct_keys.contains(&ns_key) { continue; }
                    for dk in exports.by_ns.get(&ns_key).into_iter().flatten() {
                        if idx.decls.get(dk).is_some_and(|(_, d)| can_see(cur_mod, &dk.module, &d.vis)) && seen.insert(dk) {
                            matched.push(IdentResolution::ImportedDecl(dk.clone()));
                        }
                    }
                }
                if !matched.is_empty() { return matched; }
            }
        }
        Vec::new()
    }
}
