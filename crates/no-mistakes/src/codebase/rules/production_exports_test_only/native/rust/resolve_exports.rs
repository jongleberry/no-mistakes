use super::parse_bindings::RustNs;
use super::resolve_index::{DeclKey, ModIndex, ModKey};
use super::resolve_paths::follow_reexports;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Default)]
pub(super) struct ModuleExports {
    /// `(spelling, winning_ns) -> declarations exported by this module in that namespace`.
    pub(super) by_ns: HashMap<(String, RustNs), Vec<DeclKey>>,
    /// `(spelling, ns)` keys owned directly by this module (own decl or resolved explicit `pub use`).
    pub(super) direct_keys: HashSet<(String, RustNs)>,
    /// Names bound by an external `pub use` in this module (unknown namespace).
    pub(super) external_names: HashSet<String>,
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
            if idx.exports_cache.contains_key(m) {
                continue;
            }
            let self_loop = idx.glob_reexports.get(m).is_some_and(|gs| gs.contains(m));
            if !self_loop {
                let mut exp = direct_exports(m, idx);
                let targets = idx.glob_reexports.get(m).cloned().unwrap_or_default();
                for target in targets {
                    if let Some(child) = idx.exports_cache.get(&target) {
                        merge_glob_child(&mut exp, child);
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
            for target in targets {
                if !scc_set.contains(&target) {
                    if let Some(child) = idx.exports_cache.get(&target) {
                        merge_glob_child(local.get_mut(m).expect("scc member"), child);
                    }
                }
            }
        }
        loop {
            let mut changed = false;
            for m in &scc {
                let targets = idx.glob_reexports.get(m).cloned().unwrap_or_default();
                for target in targets {
                    if scc_set.contains(&target) && &target != m {
                        let child = local[&target].clone();
                        if merge_glob_child(local.get_mut(m).expect("scc member"), &child) {
                            changed = true;
                        }
                    }
                }
            }
            if !changed {
                break;
            }
        }
        idx.exports_cache.extend(local);
    }
    idx.exports_cache.get(module).cloned().unwrap_or_default()
}

fn direct_exports(module: &ModKey, idx: &ModIndex) -> ModuleExports {
    let mut exp = ModuleExports::default();
    let mut insert_direct = |name: &str, dk: DeclKey| {
        let ns = idx.decls.get(&dk).map_or(RustNs::BOTH, |(_, d)| d.ns);
        for bit in [RustNs::TYPE, RustNs::VALUE] {
            if ns.contains(bit) {
                let k = (name.to_owned(), bit);
                exp.direct_keys.insert(k.clone());
                let list = exp.by_ns.entry(k).or_default();
                if !list.contains(&dk) {
                    list.push(dk.clone());
                }
            }
        }
    };
    for key in idx.decls_by_mod.get(module).into_iter().flatten() {
        insert_direct(&key.name, key.clone());
    }
    for key in idx.reexports_by_mod.get(module).into_iter().flatten() {
        if let Some(resolved) = follow_reexports(key.clone(), idx) {
            insert_direct(&key.name, resolved);
        }
    }
    if let Some(ext) = idx.external_reexports_by_mod.get(module) {
        exp.external_names.extend(ext.iter().cloned());
    }
    exp
}

fn merge_glob_child(parent: &mut ModuleExports, child: &ModuleExports) -> bool {
    let mut changed = false;
    for (k, decls) in &child.by_ns {
        if parent.direct_keys.contains(k) {
            continue;
        }
        let list = parent.by_ns.entry(k.clone()).or_default();
        for dk in decls {
            if !list.contains(dk) {
                list.push(dk.clone());
                changed = true;
            }
        }
    }
    for name in &child.external_names {
        if parent.external_names.insert(name.clone()) {
            changed = true;
        }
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
        index: 0,
        indices: HashMap::new(),
        lowlink: HashMap::new(),
        stack: Vec::new(),
        on_stack: HashSet::new(),
        sccs: Vec::new(),
    };
    strongconnect(root, idx, &mut state);
    state.sccs
}

fn strongconnect(v: &ModKey, idx: &ModIndex, st: &mut Tarjan) {
    if idx.exports_cache.contains_key(v) {
        return;
    }
    let v_idx = st.index;
    st.index += 1;
    st.indices.insert(v.clone(), v_idx);
    st.lowlink.insert(v.clone(), v_idx);
    st.stack.push(v.clone());
    st.on_stack.insert(v.clone());
    for w in idx.glob_reexports.get(v).into_iter().flatten() {
        if idx.exports_cache.contains_key(w) {
            continue;
        }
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
            if done {
                break;
            }
        }
        st.sccs.push(scc);
    }
}
