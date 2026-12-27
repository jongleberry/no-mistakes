use super::parse_bindings::RustNs;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::follow_reexports_all;
use super::resolve_vis::can_see;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default)]
pub(super) struct ModuleExports {
    /// `(spelling, winning_ns) -> (decl_key, is_cfg_gated)` exported in that namespace.
    pub(super) by_ns: HashMap<(String, RustNs), Vec<(DeclKey, bool)>>,
    /// `(spelling, ns)` keys owned unconditionally by this module (non-cfg own decl or `pub use`).
    pub(super) direct_keys: HashSet<(String, RustNs)>,
    /// Local enum variants shadow outer names without a standalone declaration key.
    pub(super) variants: super::parse::VariantNamespaces,
    /// Names bound by an external `pub use` in this module (`name -> has_unconditional`).
    pub(super) external_names: HashMap<String, bool>,
}

/// Memoized module export map computation with Tarjan SCC + fixed-point for glob cycles.
/// Each module's export map is computed once (avoiding exponential path walks on diamond chains);
/// merging child maps into parents also costs in proportion to the exported names.
pub(super) fn module_exports(module: &ModKey, idx: &mut ModIndex) -> ModuleExports {
    if let Some(cached) = idx.exports_cache.get(module) {
        return cached.clone();
    }
    let sccs = tarjan_sccs(module, idx);
    for scc in sccs {
        if scc.len() == 1 {
            let m = &scc[0];
            if idx.exports_cache.contains_key(m) { continue; }
            let self_loop = idx.glob_reexports.get(m).is_some_and(|gs| gs.iter().any(|(t, _)| t == m));
            if !self_loop {
                let mut exp = direct_exports(m, idx);
                let targets = idx.glob_reexports.get(m).cloned().unwrap_or_default();
                for (target, glob_cfg) in targets {
                    if let Some(child) = idx.exports_cache.get(&target) {
                        merge_glob_child(&mut exp, child, glob_cfg);
                    }
                }
                idx.exports_cache.insert(m.clone(), exp);
                continue;
            }
        }
        let scc_set: HashSet<ModKey> = scc.iter().cloned().collect();
        let mut local: HashMap<ModKey, ModuleExports> =
            scc.iter().map(|m| (m.clone(), direct_exports(m, idx))).collect();
        for m in &scc {
            let targets = idx.glob_reexports.get(m).cloned().unwrap_or_default();
            for (target, glob_cfg) in targets {
                if !scc_set.contains(&target) {
                    if let Some(child) = idx.exports_cache.get(&target) {
                        merge_glob_child(local.get_mut(m).expect("scc member"), child, glob_cfg);
                    }
                }
            }
        }
        loop {
            let mut changed = false;
            for m in &scc {
                let targets = idx.glob_reexports.get(m).cloned().unwrap_or_default();
                for (target, glob_cfg) in targets {
                    if scc_set.contains(&target) && &target != m {
                        let child = local[&target].clone();
                        if merge_glob_child(local.get_mut(m).expect("scc member"), &child, glob_cfg) {
                            changed = true;
                        }
                    }
                }
            }
            if !changed { break; }
        }
        idx.exports_cache.extend(local);
    }
    idx.exports_cache.get(module).cloned().unwrap_or_default()
}

fn upsert_export(list: &mut Vec<(DeclKey, bool)>, dk: DeclKey, cfg: bool) -> bool {
    if let Some((_, existing)) = list.iter_mut().find(|(k, _)| k == &dk) {
        let next = *existing && cfg;
        let changed = next != *existing;
        *existing = next;
        changed
    } else {
        list.push((dk, cfg));
        true
    }
}

fn direct_exports(module: &ModKey, idx: &ModIndex) -> ModuleExports {
    let mut exp = ModuleExports::default();
    let mut insert = |name: &str, dk: DeclKey, export_cfg: bool, uncond_direct: bool| {
        let ns = idx.decls.get(&dk).map_or(RustNs::BOTH, |(_, d)| d.ns);
        for bit in [RustNs::TYPE, RustNs::VALUE] {
            if ns.contains(bit) {
                let k = (name.to_owned(), bit);
                if uncond_direct { exp.direct_keys.insert(k.clone()); }
                upsert_export(exp.by_ns.entry(k).or_default(), dk.clone(), export_cfg);
            }
        }
    };
    for key in idx.decls_by_mod.get(module).into_iter().flatten() {
        let cfg = idx.decls.get(key).is_some_and(|(_, d)| d.is_cfg_gated);
        insert(&key.name, key.clone(), cfg, !cfg);
    }
    for key in idx.reexports_by_mod.get(module).into_iter().flatten() {
        for (target_mod, target_name, re_cfg) in idx.reexports.get(key).into_iter().flatten() {
            let next = DeclKey { module: target_mod.clone(), name: target_name.clone() };
            for (resolved, path_cfg) in follow_reexports_all(next, idx) {
                insert(&key.name, resolved, *re_cfg || path_cfg, !*re_cfg);
            }
        }
    }
    if let Some(ext) = idx.external_reexports_by_mod.get(module) {
        for (name, uncond) in ext {
            let e = exp.external_names.entry(name.clone()).or_insert(false);
            *e |= *uncond;
        }
    }
    exp
}

fn merge_glob_child(parent: &mut ModuleExports, child: &ModuleExports, glob_cfg: bool) -> bool {
    let mut changed = false;
    for (k, decls) in &child.by_ns {
        if parent.direct_keys.contains(k) { continue; }
        let list = parent.by_ns.entry(k.clone()).or_default();
        for (dk, child_cfg) in decls {
            if upsert_export(list, dk.clone(), glob_cfg || *child_cfg) { changed = true; }
        }
    }
    for (name, child_uncond) in &child.external_names {
        let uncond = !glob_cfg && *child_uncond;
        let entry = parent.external_names.entry(name.clone()).or_insert(false);
        if uncond && !*entry { *entry = true; changed = true; }
    }
    changed
}

struct Tarjan {
    index: usize,
    indices: HashMap<ModKey, usize>,
    lowlink: HashMap<ModKey, usize>,
    stack: Vec<ModKey>,
    on_stack: HashSet<ModKey>,
    sccs: Vec<Vec<ModKey>>,
}

fn tarjan_sccs(root: &ModKey, idx: &ModIndex) -> Vec<Vec<ModKey>> {
    let mut state = Tarjan {
        index: 0, indices: HashMap::new(), lowlink: HashMap::new(),
        stack: Vec::new(), on_stack: HashSet::new(), sccs: Vec::new(),
    };
    strongconnect(root, idx, &mut state);
    state.sccs
}

fn strongconnect(v: &ModKey, idx: &ModIndex, st: &mut Tarjan) {
    if idx.exports_cache.contains_key(v) { return; }
    let v_idx = st.index;
    st.index += 1;
    st.indices.insert(v.clone(), v_idx);
    st.lowlink.insert(v.clone(), v_idx);
    st.stack.push(v.clone());
    st.on_stack.insert(v.clone());
    for (w, _) in idx.glob_reexports.get(v).into_iter().flatten() {
        if idx.exports_cache.contains_key(w) { continue; }
        if !st.indices.contains_key(w) {
            strongconnect(w, idx, st);
            let low = st.lowlink[v].min(st.lowlink[w]);
            st.lowlink.insert(v.clone(), low);
        } else if st.on_stack.contains(w) {
            let low = st.lowlink[v].min(st.indices[w]);
            st.lowlink.insert(v.clone(), low);
        }
    }
    if st.lowlink[v] == v_idx {
        let mut scc = Vec::new();
        while let Some(w) = st.stack.pop() {
            st.on_stack.remove(&w);
            let done = &w == v;
            scc.push(w);
            if done { break; }
        }
        st.sccs.push(scc);
    }
}

impl ModuleExports {
    pub(super) fn shadows_module(&self, name: &str, consumer: &ModKey, idx: &ModIndex) -> bool {
        self.external_names.get(name) == Some(&true)
            || self.by_ns.get(&(name.to_owned(), RustNs::TYPE)).is_some_and(|items| {
                items.iter().any(|(key, cfg)| {
                    !cfg && idx.decls.get(key).is_some_and(|(_, d)| can_see(consumer, &key.module, &d.vis))
                })
            })
    }
}
