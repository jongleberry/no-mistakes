use super::Fields;
use rustc_hash::{FxHashMap, FxHashSet};

/// A function-local binding or direct static property slot carrying an intact
/// `LastEvaluatedKey` (`Var`, `Prop`), or tracking an item value produced by
/// `.find()` / `for ... of` (`PendingItem`, `MatchedItem`), on the current live path.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum KeySlot {
    Var(u32),
    Prop(u32, String),
    PendingItem(u32),
    MatchedItem(u32),
}

impl KeySlot {
    pub fn binding(&self) -> u32 {
        match self {
            Self::Var(b) | Self::Prop(b, _) | Self::PendingItem(b) | Self::MatchedItem(b) => *b,
        }
    }

    pub fn is_cursor_slot(&self) -> bool {
        matches!(self, Self::Var(_) | Self::Prop(_, _))
    }
}

/// Snapshot of cursor read/mutation evidence and definite key bindings on a
/// single control-flow edge.
#[derive(Clone, Default)]
pub(crate) struct CursorExit {
    pub mutations: FxHashMap<usize, Fields>,
    pub keys: FxHashMap<KeySlot, Vec<usize>>,
    pub is_entry_skip: bool,
}

/// Break and continue edges captured while walking a loop body.
#[derive(Default)]
pub(crate) struct LoopCursor {
    pub exits: Vec<CursorExit>,
    pub continues: Vec<CursorExit>,
}

/// Function-local MUST-flow state tracking cursor slots (`Var`, `Prop`) that
/// definitely hold an intact `LastEvaluatedKey`, and item slots (`PendingItem`,
/// `MatchedItem`) from `.find()` / `for ... of`.
pub(crate) struct CursorFlow {
    pub keys: FxHashMap<KeySlot, Vec<usize>>,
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

    pub fn insert_key(&mut self, slot: KeySlot, call: usize) {
        self.keys.insert(slot, vec![call]);
    }

    pub fn remove_slot_and_aliases(&mut self, slot: &KeySlot) {
        let Some(removed) = self.keys.remove(slot) else {
            return;
        };
        if slot.is_cursor_slot() {
            self.keys.retain(|other, calls| {
                !other.is_cursor_slot() || !calls.iter().any(|c| removed.contains(c))
            });
        }
    }
}

/// Join two live `(mutations, keys)` states.
///
/// A slot keeps a call origin when both paths agree on it, or when the other
/// path has handled that call's cursor: `cursor_handled()` for cursor slots
/// (`Var`, `Prop`) and the stricter `cursor_absent` for item slots
/// (`PendingItem`, `MatchedItem`).
pub(crate) fn join_cursor_state(
    m1: &mut FxHashMap<usize, Fields>,
    k1: &mut FxHashMap<KeySlot, Vec<usize>>,
    mut m2: FxHashMap<usize, Fields>,
    k2: FxHashMap<KeySlot, Vec<usize>>,
) {
    let mut joined = FxHashMap::default();
    let keep = |slot: &KeySlot, m: &FxHashMap<usize, Fields>, c: usize| {
        m.get(&c).is_some_and(|f| {
            if slot.is_cursor_slot() {
                f.cursor_handled()
            } else {
                f.cursor_absent
            }
        })
    };
    for (slot, calls1) in k1.iter() {
        let other = k2.get(slot);
        let mut kept: Vec<usize> = calls1
            .iter()
            .copied()
            .filter(|&c| other.is_some_and(|v| v.contains(&c)) || keep(slot, &m2, c))
            .collect();
        for &c in other.into_iter().flatten() {
            if !kept.contains(&c) && keep(slot, m1, c) {
                kept.push(c);
            }
        }
        if !kept.is_empty() {
            kept.sort_unstable();
            kept.dedup();
            joined.insert(slot.clone(), kept);
        }
    }
    for (slot, calls2) in k2 {
        if !k1.contains_key(&slot) {
            let mut kept: Vec<usize> = calls2.into_iter().filter(|&c| keep(&slot, m1, c)).collect();
            if !kept.is_empty() {
                kept.sort_unstable();
                kept.dedup();
                joined.insert(slot, kept);
            }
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
    k1: &mut FxHashMap<KeySlot, Vec<usize>>,
    live1: bool,
    m2: FxHashMap<usize, Fields>,
    k2: FxHashMap<KeySlot, Vec<usize>>,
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
