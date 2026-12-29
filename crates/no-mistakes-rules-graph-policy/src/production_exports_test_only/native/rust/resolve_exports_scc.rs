use super::parse::{ParsedRustFile, RustUse};
use super::resolve_index::{ModIndex, ModKey};
use std::collections::{HashMap, HashSet};

struct Tarjan {
    index: usize,
    indices: HashMap<ModKey, usize>,
    lowlink: HashMap<ModKey, usize>,
    stack: Vec<ModKey>,
    on_stack: HashSet<ModKey>,
    sccs: Vec<Vec<ModKey>>,
}

pub(super) fn tarjan_sccs(root: &ModKey, idx: &ModIndex) -> Vec<Vec<ModKey>> {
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
    for (w, _) in idx.glob_reexports.get(v).into_iter().flatten() {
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

/// Rust imports can start with a sibling import, even when that sibling
/// occurs later in the source. Expand only unambiguous lexical bindings.
pub(super) struct ImportPrefixes<'a> {
    by_name: HashMap<&'a str, Vec<&'a RustUse>>,
}

impl<'a> ImportPrefixes<'a> {
    pub(super) fn new(file: &'a ParsedRustFile) -> Self {
        let mut by_name: HashMap<&str, Vec<&RustUse>> = HashMap::new();
        for u in file.uses.iter().filter(|u| !u.is_glob) {
            if let Some(name) = u.alias.as_ref().or_else(|| u.segments.last()) {
                by_name.entry(name).or_default().push(u);
            }
        }
        Self { by_name }
    }

    pub(super) fn expand(&self, u: &RustUse) -> (Vec<String>, bool) {
        let mut conditional = u.is_cfg_gated;
        let mut path = u.segments.clone();
        let mut scope = &u.scope;
        let mut seen = HashSet::new();
        while let Some(name) = path.first() {
            if matches!(name.as_str(), "crate" | "self" | "super") || !seen.insert(name.clone()) {
                break;
            }
            let Some(bindings) = self.by_name.get(name.as_str()) else {
                break;
            };
            let visible = || {
                bindings.iter().copied().filter(|b| {
                    b.mod_path == u.mod_path
                        && scope.starts_with(&b.scope)
                        && (u.in_cfg_test || !b.in_cfg_test)
                })
            };
            let Some(depth) = visible().map(|b| b.scope.len()).max() else {
                break;
            };
            let mut candidates = visible().filter(|b| b.scope.len() == depth);
            let Some(binding) = candidates.next() else {
                break;
            };
            if candidates.next().is_some() || binding.segments.first() == Some(name) {
                break;
            }
            conditional |= binding.is_cfg_gated;
            scope = &binding.scope;
            path.splice(..1, binding.segments.iter().cloned());
        }
        (path, conditional)
    }
}
