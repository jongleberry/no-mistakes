use super::parse::RustIdentRef;
use super::parse_bindings::RustNs;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_scope::{ExplicitBinding, FileScopes, GlobLevel, IdentResolution, NsScopedMap};
use super::resolve_scope_pat_value::collect_pat_globs;
use super::resolve_vis::can_see;
use std::collections::HashSet;

pub(super) fn binding_is_pat_value(binding: &ExplicitBinding, idx: &ModIndex) -> bool {
    match binding {
        ExplicitBinding::Decl(dk) => idx.decls.get(dk).is_some_and(|(_, d)| d.is_pat_value),
        ExplicitBinding::ShadowOnly { is_pat_value } => *is_pat_value,
    }
}

pub(super) fn collect_explicit(
    map: &NsScopedMap,
    key: &(Vec<String>, Vec<usize>, String, RustNs),
    seen: &mut HashSet<DeclKey>,
    out: &mut Vec<IdentResolution>,
) -> bool {
    let Some(entries) = map.get(key) else {
        return false;
    };
    let mut has_uncond = false;
    for e in entries {
        if let ExplicitBinding::Decl(dk) = &e.binding {
            if seen.insert(dk.clone()) {
                out.push(IdentResolution::ImportedDecl(dk.clone()));
            }
        }
        if !e.is_cfg_gated {
            has_uncond = true;
        }
    }
    has_uncond
}

pub(super) fn collect_globs(
    level_globs: &GlobLevel,
    (name, ns): (&str, RustNs),
    cur_mod: &ModKey,
    is_test: bool,
    idx: &ModIndex,
    seen: &mut HashSet<DeclKey>,
    out: &mut Vec<IdentResolution>,
) -> bool {
    let ns_key = (name.to_owned(), ns);
    let mut has_uncond = false;
    for (glob_is_test, glob_is_cfg, exports) in level_globs {
        if *glob_is_test && !is_test {
            continue;
        }
        has_uncond |= !*glob_is_cfg && exports.variant_in(name, ns, is_test);
        if is_test
            && exports.external_names.get(name).copied().unwrap_or(false)
            && !exports.direct_keys.contains(&ns_key)
        {
            continue;
        }
        for (dk, export_cfg) in exports.by_ns.get(&ns_key).into_iter().flatten() {
            if let Some((_, d)) = idx.decls.get(dk) {
                if can_see(cur_mod, &dk.module, &d.vis) {
                    if seen.insert(dk.clone()) {
                        out.push(IdentResolution::ImportedDecl(dk.clone()));
                    }
                    if !*glob_is_cfg && !*export_cfg && !d.is_cfg_gated {
                        has_uncond = true;
                    }
                }
            }
        }
    }
    has_uncond
}

fn collect_pat_explicit(
    map: &NsScopedMap,
    key: &(Vec<String>, Vec<usize>, String, RustNs),
    idx: &ModIndex,
    seen: &mut HashSet<DeclKey>,
    out: &mut Vec<IdentResolution>,
) -> bool {
    let Some(entries) = map.get(key) else {
        return false;
    };
    let mut has_uncond = false;
    for e in entries {
        if let ExplicitBinding::Decl(dk) = &e.binding {
            if binding_is_pat_value(&e.binding, idx) && seen.insert(dk.clone()) {
                out.push(IdentResolution::ImportedDecl(dk.clone()));
            }
        }
        if !e.is_cfg_gated {
            has_uncond = true;
        }
    }
    has_uncond
}

impl FileScopes {
    /// A plain `Pat::Ident` (no `ref`, `mut`, or `@`) stops at the first scope level with an
    /// unconditional visible value (even a `fn`) and credits only pattern values (`const`,
    /// `static`, unit/tuple `struct`) from that level. Conditional bindings add targets without
    /// stopping lookup, except that a conditional enum variant from an unconditional glob
    /// stops lookup in test code: it can shadow the outer export under test.
    pub(super) fn resolve_pat_ident(
        &self,
        iref: &RustIdentRef,
        cur_mod: &ModKey,
        is_test: bool,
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
                RustNs::VALUE,
            );
            if is_test && collect_pat_explicit(&self.test_explicit, &key, idx, &mut seen, &mut out)
            {
                return out;
            }
            if len == 0 {
                let same = DeclKey {
                    module: cur_mod.clone(),
                    name: iref.name.clone(),
                };
                if let Some((_, d)) = idx.decls.get(&same) {
                    if d.ns.intersects(RustNs::VALUE) {
                        if d.is_pat_value && seen.insert(same.clone()) {
                            out.push(IdentResolution::SameModuleDecl(same));
                        }
                        if !d.is_cfg_gated {
                            return out;
                        }
                    }
                }
            }
            if collect_pat_explicit(&self.prod_explicit, &key, idx, &mut seen, &mut out) {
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
            if let Some(level_globs) = self.globs.get(&(iref.mod_path.clone(), scope_prefix)) {
                if collect_pat_globs(
                    level_globs,
                    &iref.name,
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
