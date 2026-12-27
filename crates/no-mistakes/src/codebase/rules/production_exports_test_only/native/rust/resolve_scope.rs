use super::parse::{ParsedRustFile, RustIdentRef};
use super::parse_bindings::{LocalShadow, RustNs};
use super::resolve_exports::{module_exports, ModuleExports};
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::{extend_mod, is_local_or_ws_path, resolve_item_path_all, ScopedMap};
use super::resolve_reexports::{imported_modules, ImportPrefixes};
use super::resolve_scope_pat::{collect_explicit, collect_globs};
use crate::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone)]
pub(super) enum ExplicitBinding {
    Decl(DeclKey),
    ShadowOnly { is_pat_value: bool },
}

#[derive(Clone)]
pub(super) struct ScopedBinding {
    pub(super) binding: ExplicitBinding,
    pub(super) is_cfg_gated: bool,
}

pub(super) enum IdentResolution {
    SameModuleDecl(DeclKey),
    ImportedDecl(DeclKey),
}

pub(super) type NsScopedMap = HashMap<(Vec<String>, Vec<usize>, String, RustNs), Vec<ScopedBinding>>;
pub(super) type ModuleGlobLevel = Vec<(bool, bool, ModKey)>;
pub(super) type GlobLevel = Vec<(bool, bool, ModuleExports)>;

#[derive(Default)]
pub(super) struct FileScopes {
    pub(super) prod_explicit: NsScopedMap,
    pub(super) test_explicit: NsScopedMap,
    /// `(mod_path, scope, name) -> has_unconditional_external_use`.
    pub(super) prod_external_uses: ScopedMap<bool>,
    pub(super) external_uses: HashMap<(Vec<String>, Vec<usize>, String), bool>,
    pub(super) unresolved_globs: HashSet<(Vec<String>, Vec<usize>)>,
    pub(super) prod_mod_aliases: ScopedMap<Vec<ModKey>>,
    pub(super) test_mod_aliases: ScopedMap<Vec<ModKey>>,
    pub(super) module_globs: HashMap<(Vec<String>, Vec<usize>), ModuleGlobLevel>,
    pub(super) globs: HashMap<(Vec<String>, Vec<usize>), GlobLevel>,
}

fn push_ns_binding(
    map: &mut NsScopedMap,
    loc: (&[String], &[usize], &str),
    ns: RustNs,
    entry: ScopedBinding,
) {
    for bit in [RustNs::TYPE, RustNs::VALUE] {
        if ns.contains(bit) {
            let key = (loc.0.to_vec(), loc.1.to_vec(), loc.2.to_owned(), bit);
            map.entry(key).or_default().push(entry.clone());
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
            let entry = ScopedBinding { binding: ExplicitBinding::ShadowOnly { is_pat_value: b.is_pat_value }, is_cfg_gated: b.is_cfg_gated };
            push_ns_binding(map, (&b.mod_path, &b.scope, &b.name), b.ns, entry);
        }
        let prefixes = ImportPrefixes::new(pf);
        for u in &pf.uses {
            let segments = prefixes.expand(u);
            let is_test = file_is_test || u.in_cfg_test;
            let cur_mod = extend_mod(base_mod, &u.mod_path);
            if u.is_glob {
                let targets = imported_modules(&cur_mod, &segments, ws, idx);
                for (target_mod, path_cfg) in &targets {
                    scopes.module_globs.entry((u.mod_path.clone(), u.scope.clone())).or_default().push((is_test, u.is_cfg_gated || *path_cfg, target_mod.clone()));
                    let exports = module_exports(target_mod, idx);
                    scopes.globs.entry((u.mod_path.clone(), u.scope.clone())).or_default().push((is_test, u.is_cfg_gated || *path_cfg, exports));
                }
                if targets.is_empty() {
                    scopes.unresolved_globs.insert((u.mod_path.clone(), u.scope.clone()));
                    if !u.is_reexport && !is_test && is_local_or_ws_path(&cur_mod, &u.segments, ws) {
                        idx.unanalyzable.push((
                            file.to_path_buf(), u.line,
                            format!("unresolved Rust glob import `{}::*`", u.segments.join("::")),
                        ));
                        idx.broken_crates.insert(base_mod.crate_dir.clone());
                    }
                }
                continue;
            }
            let local = u.alias.clone().or_else(|| u.segments.last().cloned()).unwrap_or_default();
            let resolved_decls = resolve_item_path_all(&cur_mod, &segments, ws, idx);
            if local == "_" {
                if !u.is_reexport {
                    for (decl_key, _) in &resolved_decls { on_use(decl_key, &cur_mod, is_test, idx); }
                }
                continue;
            }
            let mut resolved_any = false;
            for (decl_key, path_cfg) in resolved_decls {
                resolved_any = true;
                if !u.is_reexport { on_use(&decl_key, &cur_mod, is_test, idx); }
                let ns = idx.decls.get(&decl_key).map_or(RustNs::NONE, |(_, d)| d.ns);
                let map = if is_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
                let entry = ScopedBinding { binding: ExplicitBinding::Decl(decl_key), is_cfg_gated: u.is_cfg_gated || path_cfg };
                push_ns_binding(map, (&u.mod_path, &u.scope, &local), ns, entry);
            }
            for (target_mod, path_cfg) in imported_modules(&cur_mod, &segments, ws, idx) {
                resolved_any = true;
                let mod_map = if is_test { &mut scopes.test_mod_aliases } else { &mut scopes.prod_mod_aliases };
                let list = mod_map.entry((u.mod_path.clone(), u.scope.clone(), local.clone())).or_default();
                if !list.contains(&target_mod) { list.push(target_mod); }
                let map = if is_test { &mut scopes.test_explicit } else { &mut scopes.prod_explicit };
                let entry = ScopedBinding { binding: ExplicitBinding::ShadowOnly { is_pat_value: false }, is_cfg_gated: u.is_cfg_gated || path_cfg };
                push_ns_binding(map, (&u.mod_path, &u.scope, &local), RustNs::TYPE, entry);
            }
            if !resolved_any {
                if !is_test && !u.is_cfg_gated {
                    scopes.prod_external_uses.insert((u.mod_path.clone(), u.scope.clone(), local.clone()), true);
                }
                let uncond = scopes.external_uses.entry((u.mod_path.clone(), u.scope.clone(), local)).or_insert(false);
                if !u.is_cfg_gated { *uncond = true; }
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
        if shadowed { active_ns = active_ns.without(RustNs::VALUE); }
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
        let mut out = Vec::new();
        let mut seen: HashSet<DeclKey> = HashSet::new();
        for len in (0..=iref.scope.len()).rev() {
            let scope_prefix = iref.scope[..len].to_vec();
            let key = (iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone(), ns);
            if is_test && collect_explicit(&self.test_explicit, &key, &mut seen, &mut out) { return out; }
            if len == 0 {
                let same = DeclKey { module: cur_mod.clone(), name: iref.name.clone() };
                if let Some((_, d)) = idx.decls.get(&same) {
                    if d.ns.intersects(ns) {
                        if seen.insert(same.clone()) { out.push(IdentResolution::SameModuleDecl(same)); }
                        if !d.is_cfg_gated { return out; }
                    }
                }
            }
            if collect_explicit(&self.prod_explicit, &key, &mut seen, &mut out) { return out; }
            if is_test && self.external_uses.get(&(iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone())).copied().unwrap_or(false) {
                return out;
            }
            if let Some(globs) = self.globs.get(&(iref.mod_path.clone(), scope_prefix)) {
                if collect_globs(globs, (&iref.name, ns), cur_mod, is_test, idx, &mut seen, &mut out) { return out; }
            }
        }
        out
    }
}
