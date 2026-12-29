use super::parse::RustIdentRef;
use super::parse_bindings::RustNs;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_scope::{FileScopes, GlobLevel, IdentResolution, NsScopedMap};
use super::resolve_scope_pat::binding_is_pat_value;
use super::resolve_vis::can_see;
use std::collections::HashSet;

pub(super) fn collect_pat_globs(
    level_globs: &GlobLevel,
    name: &str,
    cur_mod: &ModKey,
    is_test: bool,
    idx: &ModIndex,
    seen: &mut HashSet<DeclKey>,
    out: &mut Vec<IdentResolution>,
) -> bool {
    let ns_key = (name.to_owned(), RustNs::VALUE);
    let mut has_uncond_val = false;
    for (glob_is_test, glob_is_cfg, exports) in level_globs {
        if *glob_is_test && !is_test {
            continue;
        }
        has_uncond_val |= !*glob_is_cfg && exports.variant_in(name, RustNs::VALUE, is_test);
        if is_test
            && exports.external_names.get(name).copied().unwrap_or(false)
            && !exports.direct_keys.contains(&ns_key)
        {
            continue;
        }
        for (dk, export_cfg) in exports.by_ns.get(&ns_key).into_iter().flatten() {
            if let Some((_, d)) = idx.decls.get(dk) {
                if can_see(cur_mod, &dk.module, &d.vis) {
                    if d.is_pat_value && seen.insert(dk.clone()) {
                        out.push(IdentResolution::ImportedDecl(dk.clone()));
                    }
                    if !*glob_is_cfg && !*export_cfg && !d.is_cfg_gated {
                        has_uncond_val = true;
                    }
                }
            }
        }
    }
    has_uncond_val
}

fn check_explicit_pat_value(
    map: &NsScopedMap,
    key: &(Vec<String>, Vec<usize>, String, RustNs),
    idx: &ModIndex,
) -> Option<bool> {
    let entries = map.get(key)?;
    if entries
        .iter()
        .any(|e| binding_is_pat_value(&e.binding, idx))
    {
        return Some(true);
    }
    entries.iter().any(|e| !e.is_cfg_gated).then_some(false)
}

impl FileScopes {
    /// True if a plain `Pat::Ident` of `iref.name` could resolve to a pattern value instead of
    /// introducing a fresh local binding. Uses the same level-stopping order as `resolve_pat_ident`.
    pub(super) fn may_be_pat_value_in_scope(
        &self,
        iref: &RustIdentRef,
        cur_mod: &ModKey,
        is_test: bool,
        idx: &ModIndex,
    ) -> bool {
        for len in (0..=iref.scope.len()).rev() {
            let scope_prefix = iref.scope[..len].to_vec();
            if self.external_uses.contains_key(&(
                iref.mod_path.clone(),
                scope_prefix.clone(),
                iref.name.clone(),
            )) || self
                .unresolved_globs
                .contains(&(iref.mod_path.clone(), scope_prefix.clone()))
            {
                return true;
            }
            let key = (
                iref.mod_path.clone(),
                scope_prefix.clone(),
                iref.name.clone(),
                RustNs::VALUE,
            );
            if is_test {
                if let Some(res) = check_explicit_pat_value(&self.test_explicit, &key, idx) {
                    return res;
                }
            }
            if len == 0 {
                let same = DeclKey {
                    module: cur_mod.clone(),
                    name: iref.name.clone(),
                };
                if let Some((_, d)) = idx.decls.get(&same) {
                    if d.ns.intersects(RustNs::VALUE) {
                        if d.is_pat_value {
                            return true;
                        }
                        if !d.is_cfg_gated {
                            return false;
                        }
                    }
                }
            }
            if let Some(res) = check_explicit_pat_value(&self.prod_explicit, &key, idx) {
                return res;
            }
            if let Some(level_globs) = self.globs.get(&(iref.mod_path.clone(), scope_prefix)) {
                let ns_key = (iref.name.clone(), RustNs::VALUE);
                let mut has_uncond_val = false;
                for (glob_is_test, glob_is_cfg, exports) in level_globs {
                    if *glob_is_test && !is_test {
                        continue;
                    }
                    if exports.variant_in(&iref.name, RustNs::VALUE, is_test) {
                        return true;
                    }
                    if exports.external_names.contains_key(&iref.name) {
                        return true;
                    }
                    for (dk, export_cfg) in exports.by_ns.get(&ns_key).into_iter().flatten() {
                        if let Some((_, d)) = idx.decls.get(dk) {
                            if can_see(cur_mod, &dk.module, &d.vis) {
                                if d.is_pat_value {
                                    return true;
                                }
                                if !*glob_is_cfg && !*export_cfg && !d.is_cfg_gated {
                                    has_uncond_val = true;
                                }
                            }
                        }
                    }
                }
                if has_uncond_val {
                    return false;
                }
            }
        }
        false
    }
}
