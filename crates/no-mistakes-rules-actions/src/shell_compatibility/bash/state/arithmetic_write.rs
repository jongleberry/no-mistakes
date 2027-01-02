use super::{ArrayState, State, UnanalyzableReason};
use rustc_hash::FxHashSet;

impl State {
    pub fn apply_arithmetic_write(
        &mut self,
        name: Option<&str>,
        mut invalidate: impl FnMut(Option<&str>),
    ) {
        if let Some(name) = name {
            self.mark_arith_write(name);
            invalidate(Some(name));
            return;
        }
        invalidate(None);
        self.record_dynamic_scalar();
        let names: Vec<_> = self.arrays.keys().cloned().collect();
        for name in names {
            self.mark_arith_write(&name);
        }
    }

    pub fn widen_unanalyzable(&mut self, empties: &FxHashSet<String>, touches: &FxHashSet<String>) {
        for name in empties {
            if self.arrays.get(name) == Some(&ArrayState::Nonempty) {
                self.arrays.remove(name);
                self.unanalyzable
                    .insert(name.clone(), UnanalyzableReason::LoopWidening);
            }
            self.conditional.remove(name);
            self.static_elements.remove(name);
        }
        for name in touches {
            self.static_elements.remove(name);
            self.invalidate_condition_var(name);
        }
    }
}
