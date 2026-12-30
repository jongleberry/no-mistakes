use super::parse::{RustIdentRef, RustUse};
use super::parse_bindings::{LocalShadow, RustNs};
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::is_local_or_ws_path;
use super::resolve_scope::{FileScopes, IdentResolution};
use super::resolve_scope_pat::{collect_explicit, collect_globs};
use no_mistakes_core::codebase::dependencies::graph::rust_test_facts::OrdinaryWorkspace;
use std::collections::HashSet;
use std::path::Path;

impl FileScopes {
    pub(super) fn unresolved_glob(
        &mut self,
        u: &RustUse,
        is_test: bool,
        cur: &ModKey,
        ws: &OrdinaryWorkspace,
        idx: &mut ModIndex,
        file: &Path,
    ) {
        self.unresolved_globs
            .insert((u.mod_path.clone(), u.scope.clone()));
        if !u.is_reexport && !is_test && is_local_or_ws_path(cur, &u.segments, ws) {
            idx.unanalyzable.push((
                file.to_path_buf(),
                u.line,
                format!("unresolved Rust glob import `{}::*`", u.segments.join("::")),
            ));
            idx.broken_crates.insert(cur.crate_dir.clone());
        }
    }

    pub(super) fn record_external(
        &mut self,
        key: (Vec<String>, Vec<usize>, String),
        is_test: bool,
        conditional: bool,
        path: &[String],
        line: usize,
    ) {
        if !is_test && !conditional {
            if let Some(binding) = super::resolve_modules::external(path, line) {
                self.prod_external_uses.insert(key.clone(), binding);
            }
        }
        *self.external_uses.entry(key).or_default() |= !conditional;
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
        let mut out = Vec::new();
        let mut seen: HashSet<DeclKey> = HashSet::new();
        for len in (0..=iref.scope.len()).rev() {
            let scope_prefix = iref.scope[..len].to_vec();
            let key = (
                iref.mod_path.clone(),
                scope_prefix.clone(),
                iref.name.clone(),
                ns,
            );
            if is_test && collect_explicit(&self.test_explicit, &key, &mut seen, &mut out) {
                return out;
            }
            if len == 0 {
                let same = DeclKey {
                    module: cur_mod.clone(),
                    name: iref.name.clone(),
                };
                if let Some((_, d)) = idx.decls.get(&same) {
                    if d.ns.intersects(ns) {
                        if seen.insert(same.clone()) {
                            out.push(IdentResolution::SameModuleDecl(same));
                        }
                        if !d.is_cfg_gated {
                            return out;
                        }
                    }
                }
            }
            if collect_explicit(&self.prod_explicit, &key, &mut seen, &mut out) {
                return out;
            }
            if is_test
                && self
                    .external_uses
                    .get(&(
                        iref.mod_path.clone(),
                        scope_prefix.clone(),
                        iref.name.clone(),
                    ))
                    .copied()
                    .unwrap_or(false)
            {
                return out;
            }
            if let Some(globs) = self.globs.get(&(iref.mod_path.clone(), scope_prefix)) {
                if collect_globs(
                    globs,
                    (&iref.name, ns),
                    cur_mod,
                    is_test,
                    idx,
                    &mut seen,
                    &mut out,
                ) {
                    return out;
                }
            }
        }
        out
    }
}
