use super::Fields;
use rustc_hash::{FxHashMap, FxHashSet};

/// A function-local binding or direct static property slot carrying an intact
/// `LastEvaluatedKey` on the current live path.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum KeySlot {
    Var(u32),
    Prop(u32, String),
}

impl KeySlot {
    pub fn binding(&self) -> u32 {
        match self {
            Self::Var(b) | Self::Prop(b, _) => *b,
        }
    }
}

/// Snapshot of cursor read/mutation evidence and definite key bindings on a
/// single control-flow edge.
#[derive(Clone, Default)]
pub(crate) struct CursorExit {
    pub mutations: FxHashMap<usize, Fields>,
    pub keys: FxHashMap<KeySlot, usize>,
    pub is_entry_skip: bool,
}

/// Break and continue edges captured while walking a loop body.
#[derive(Default)]
pub(crate) struct LoopCursor {
    pub exits: Vec<CursorExit>,
    pub continues: Vec<CursorExit>,
}

/// Function-local MUST-flow state tracking which local variables or direct
/// object properties definitely hold an intact `LastEvaluatedKey`.
pub(crate) struct CursorFlow {
    pub keys: FxHashMap<KeySlot, usize>,
    pub live: bool,
    pub local_decls: FxHashSet<u32>,
    pub prop_locals: FxHashSet<u32>,
    pub captured_writes: FxHashSet<u32>,
    pub escaped_objects: FxHashSet<u32>,
    pub switch_breaks: Vec<(usize, Vec<CursorExit>)>,
    pub has_eval: bool,
}

impl Default for CursorFlow {
    fn default() -> Self {
        Self {
            keys: FxHashMap::default(),
            live: true,
            local_decls: FxHashSet::default(),
            prop_locals: FxHashSet::default(),
            captured_writes: FxHashSet::default(),
            escaped_objects: FxHashSet::default(),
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

    pub fn can_track_prop(&self, binding: u32) -> bool {
        !self.has_eval
            && self.prop_locals.contains(&binding)
            && !self.captured_writes.contains(&binding)
            && !self.escaped_objects.contains(&binding)
    }

    pub fn clear_var(&mut self, binding: u32) {
        self.keys.retain(|slot, _| slot.binding() != binding);
    }

    pub fn remove_slot_and_aliases(&mut self, slot: &KeySlot) {
        if let Some(call) = self.keys.remove(slot) {
            self.keys.retain(|_, &mut c| c != call);
        }
    }
}

/// Join two live `(mutations, keys)` states.
///
/// A slot keeps its call origin when both paths agree on it, or when the
/// other path proves that call's cursor is absent (`cursor_absent`).
pub(crate) fn join_cursor_state(
    m1: &mut FxHashMap<usize, Fields>,
    k1: &mut FxHashMap<KeySlot, usize>,
    mut m2: FxHashMap<usize, Fields>,
    k2: FxHashMap<KeySlot, usize>,
) {
    let mut joined = FxHashMap::default();
    for (slot, &call) in k1.iter() {
        let keep = k2.get(slot) == Some(&call)
            || (!k2.contains_key(slot) && m2.get(&call).is_some_and(|f| f.cursor_absent));
        if keep {
            joined.insert(slot.clone(), call);
        }
    }
    for (slot, call) in k2 {
        if !joined.contains_key(&slot)
            && !k1.contains_key(&slot)
            && m1.get(&call).is_some_and(|f| f.cursor_absent)
        {
            joined.insert(slot, call);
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
    k1: &mut FxHashMap<KeySlot, usize>,
    live1: bool,
    m2: FxHashMap<usize, Fields>,
    k2: FxHashMap<KeySlot, usize>,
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
