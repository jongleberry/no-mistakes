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
