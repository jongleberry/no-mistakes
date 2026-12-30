use super::Fields;
use rustc_hash::{FxHashMap, FxHashSet};

/// Snapshot of cursor read/mutation evidence and definite key bindings on a
/// single control-flow edge.
#[derive(Clone, Default)]
pub(crate) struct CursorExit {
    pub mutations: FxHashMap<usize, Fields>,
    pub keys: FxHashMap<u32, usize>,
}

/// Break and continue edges captured while walking a loop body.
#[derive(Default)]
pub(crate) struct LoopCursor {
    pub exits: Vec<CursorExit>,
    pub continues: Vec<CursorExit>,
}

/// Function-local MUST-flow state tracking which local variables definitely
/// hold an intact `LastEvaluatedKey` from a call on the current live path.
pub(crate) struct CursorFlow {
    pub keys: FxHashMap<u32, usize>,
    pub live: bool,
    pub local_decls: FxHashSet<u32>,
    pub captured_writes: FxHashSet<u32>,
    pub switch_breaks: Vec<(usize, Vec<CursorExit>)>,
    pub has_eval: bool,
}

impl Default for CursorFlow {
    fn default() -> Self {
        Self {
            keys: FxHashMap::default(),
            live: true,
            local_decls: FxHashSet::default(),
            captured_writes: FxHashSet::default(),
            switch_breaks: Vec::new(),
            has_eval: false,
        }
    }
}

impl CursorFlow {
    pub fn can_track(&self, binding: u32) -> bool {
        !self.has_eval
            && self.local_decls.contains(&binding)
            && !self.captured_writes.contains(&binding)
    }
}

/// Join two live `(mutations, keys)` states.
///
/// A binding keeps its call origin when both paths agree on it, or when the
/// other path proves that call's cursor is absent (`cursor_absent`).
pub(crate) fn join_cursor_state(
    m1: &mut FxHashMap<usize, Fields>,
    k1: &mut FxHashMap<u32, usize>,
    mut m2: FxHashMap<usize, Fields>,
    k2: FxHashMap<u32, usize>,
) {
    let mut joined = FxHashMap::default();
    for (&binding, &call) in k1.iter() {
        let keep = k2.get(&binding) == Some(&call)
            || (!k2.contains_key(&binding) && m2.get(&call).is_some_and(|f| f.cursor_absent));
        if keep {
            joined.insert(binding, call);
        }
    }
    for (binding, call) in k2 {
        if !joined.contains_key(&binding)
            && !k1.contains_key(&binding)
            && m1.get(&call).is_some_and(|f| f.cursor_absent)
        {
            joined.insert(binding, call);
        }
    }
    *k1 = joined;
    for (key, state) in m1.iter_mut() {
        state.join(m2.remove(key).unwrap_or_default());
    }
    for (key, state) in m2 {
        m1.entry(key).or_default().join(state);
    }
}

/// Join two `(mutations, keys)` states gated by liveness flags, returning
/// whether the joined point is live.
pub(crate) fn join_live_cursor(
    m1: &mut FxHashMap<usize, Fields>,
    k1: &mut FxHashMap<u32, usize>,
    live1: bool,
    m2: FxHashMap<usize, Fields>,
    k2: FxHashMap<u32, usize>,
    live2: bool,
) -> bool {
    match (live1, live2) {
        (true, true) => {
            join_cursor_state(m1, k1, m2, k2);
            true
        }
        (true, false) => true,
        (false, true) => {
            *m1 = m2;
            *k1 = k2;
            true
        }
        (false, false) => false,
    }
}
