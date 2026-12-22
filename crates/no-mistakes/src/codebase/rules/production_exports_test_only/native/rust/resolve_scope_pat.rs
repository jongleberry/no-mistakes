use super::parse::RustIdentRef;
use super::parse_bindings::RustNs;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_scope::{ExplicitBinding, FileScopes, IdentResolution};
use super::resolve_vis::can_see;
use std::collections::HashSet;

fn binding_is_pat_value(binding: &ExplicitBinding, idx: &ModIndex) -> bool {
    match binding {
        ExplicitBinding::Decl(dk) => idx.decls.get(dk).is_some_and(|(_, d)| d.is_pat_value),
        ExplicitBinding::ShadowOnly { is_pat_value } => *is_pat_value,
    }
}

impl FileScopes {
    /// A plain `Pat::Ident` (no `ref`, `mut`, or `@`) refers to a `const`, `static`, unit/tuple
    /// `struct`, or enum variant when one is in scope; credit every visible match.
    pub(super) fn resolve_pat_ident(
        &self,
        iref: &RustIdentRef,
        cur_mod: &ModKey,
        is_test: bool,
        idx: &ModIndex,
    ) -> Vec<IdentResolution> {
        for len in (0..=iref.scope.len()).rev() {
            let scope_prefix = iref.scope[..len].to_vec();
            let key = (iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone(), RustNs::VALUE);
            if is_test {
                if let Some(b) = self.test_explicit.get(&key) {
                    return match b {
                        ExplicitBinding::Decl(dk) if binding_is_pat_value(b, idx) => {
                            vec![IdentResolution::ImportedDecl(dk.clone())]
                        }
                        _ => Vec::new(),
                    };
                }
            }
            if len == 0 {
                let same = DeclKey { module: cur_mod.clone(), name: iref.name.clone() };
                if idx.decls.get(&same).is_some_and(|(_, d)| d.is_pat_value) {
                    return vec![IdentResolution::SameModuleDecl(same)];
                }
            }
            if let Some(b) = self.prod_explicit.get(&key) {
                return match b {
                    ExplicitBinding::Decl(dk) if binding_is_pat_value(b, idx) => {
                        vec![IdentResolution::ImportedDecl(dk.clone())]
                    }
                    _ => Vec::new(),
                };
            }
            if is_test && self.external_uses.contains(&(iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone())) {
                return Vec::new();
            }
            if let Some(level_globs) = self.globs.get(&(iref.mod_path.clone(), scope_prefix)) {
                let ns_key = (iref.name.clone(), RustNs::VALUE);
                let mut matched = Vec::new();
                let mut seen: HashSet<&DeclKey> = HashSet::new();
                for (glob_is_test, exports) in level_globs {
                    if *glob_is_test && !is_test { continue; }
                    if is_test && exports.external_names.contains(&iref.name) && !exports.direct_keys.contains(&ns_key) { continue; }
                    for dk in exports.by_ns.get(&ns_key).into_iter().flatten() {
                        if idx.decls.get(dk).is_some_and(|(_, d)| d.is_pat_value && can_see(cur_mod, &dk.module, &d.vis))
                            && seen.insert(dk)
                        {
                            matched.push(IdentResolution::ImportedDecl(dk.clone()));
                        }
                    }
                }
                if !matched.is_empty() { return matched; }
            }
        }
        Vec::new()
    }

    /// True if a plain `Pat::Ident` of `iref.name` could resolve to a const, static, unit/tuple
    /// struct, or enum variant (including via an external `use` or an unresolved glob) instead of
    /// introducing a fresh local binding.
    pub(super) fn may_be_pat_value_in_scope(
        &self,
        iref: &RustIdentRef,
        cur_mod: &ModKey,
        is_test: bool,
        idx: &ModIndex,
    ) -> bool {
        for len in (0..=iref.scope.len()).rev() {
            let scope_prefix = iref.scope[..len].to_vec();
            if self.external_uses.contains(&(iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone()))
                || self.unresolved_globs.contains(&(iref.mod_path.clone(), scope_prefix.clone()))
            {
                return true;
            }
            let key = (iref.mod_path.clone(), scope_prefix.clone(), iref.name.clone(), RustNs::VALUE);
            if is_test {
                if let Some(b) = self.test_explicit.get(&key) {
                    return binding_is_pat_value(b, idx);
                }
            }
            if len == 0 {
                let same = DeclKey { module: cur_mod.clone(), name: iref.name.clone() };
                if let Some((_, d)) = idx.decls.get(&same) {
                    if d.ns.intersects(RustNs::VALUE) {
                        return d.is_pat_value;
                    }
                }
            }
            if let Some(b) = self.prod_explicit.get(&key) {
                return binding_is_pat_value(b, idx);
            }
            if let Some(level_globs) = self.globs.get(&(iref.mod_path.clone(), scope_prefix)) {
                let ns_key = (iref.name.clone(), RustNs::VALUE);
                for (glob_is_test, exports) in level_globs {
                    if *glob_is_test && !is_test { continue; }
                    if exports.external_names.contains(&iref.name) { return true; }
                    if exports
                        .by_ns
                        .get(&ns_key)
                        .into_iter()
                        .flatten()
                        .any(|dk| idx.decls.get(dk).is_some_and(|(_, d)| d.is_pat_value && can_see(cur_mod, &dk.module, &d.vis)))
                    {
                        return true;
                    }
                }
            }
        }
        false
    }
}
