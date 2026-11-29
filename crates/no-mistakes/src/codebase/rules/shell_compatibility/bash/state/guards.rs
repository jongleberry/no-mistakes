use super::super::{condition::Condition, write_sets::WriteSets};
use super::{ArrayState, State};
use crate::fx::FxHashSet;

impl State {
    pub fn forget_nonempty_for_function(&mut self, index: usize, write_sets: &WriteSets) {
        self.guarded_maybe.clear();
        for (name, state) in &mut self.arrays {
            let may_change = match state {
                ArrayState::Nonempty => write_sets.emptied_after(name, index),
                ArrayState::Empty => write_sets.touched_after(name, index),
                ArrayState::MaybeEmpty => false,
            };
            if may_change {
                *state = ArrayState::MaybeEmpty;
            }
        }
        self.conditional.retain(|name, conditions| {
            if write_sets.emptied_after(name, index) {
                return false;
            }
            conditions.retain(|cond| !cond.vars().any(|var| write_sets.touched_after(var, index)));
            !conditions.is_empty()
        });
        if write_sets.dynamic_unset_after(index) {
            self.record_dynamic_unset();
        }
    }

    pub fn true_arrays(&self) -> FxHashSet<String> {
        self.arrays
            .iter()
            .filter(|&(_, s)| s.is_nonempty())
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn empty_arrays(&self) -> FxHashSet<String> {
        self.arrays
            .iter()
            .filter(|&(_, s)| *s == ArrayState::Empty)
            .map(|(name, _)| name.clone())
            .collect()
    }

    pub fn clear_current_locals(&mut self) {
        self.must_locals.clear();
        self.may_locals.clear();
    }

    pub fn redeclare_local(&mut self, name: &str, array: bool) {
        if self.must_locals.contains(name) {
            if let Some(locals) = &mut self.locals {
                locals.insert(name.to_owned());
            }
            if array && !self.arrays.contains_key(name) {
                self.write_array(name, false, true, true);
            }
            return;
        }
        let maybe_preserved = self.may_locals.contains(name)
            && self
                .arrays
                .get(name)
                .is_some_and(|s| *s != ArrayState::Empty);
        let empty = array || self.arrays.contains_key(name);
        self.declare_local(name, empty);
        if maybe_preserved {
            self.set_known(name, ArrayState::MaybeEmpty);
        }
    }

    pub fn mark_guarded_maybe(&mut self) {
        for (name, &state) in &self.arrays {
            if state == ArrayState::MaybeEmpty {
                self.guarded_maybe.insert(name.clone());
            }
        }
    }

    pub fn restrict_guarded_maybe(&mut self, allowed: &FxHashSet<String>) {
        self.guarded_maybe.retain(|name| allowed.contains(name));
    }

    pub fn record_derivation(&mut self, lhs: &str, rhs_var: &str, exact: bool) {
        self.derived_from
            .insert(lhs.to_owned(), (rhs_var.to_owned(), exact));
    }

    pub fn touch_ci_empty(&mut self, name: &str) {
        let lower = name.to_ascii_lowercase();
        if let Some(ci) = &mut self.ci_empties {
            ci.insert(lower.clone());
        }
        let matched: Vec<String> = self
            .arrays
            .keys()
            .filter(|k| k.to_ascii_lowercase() == lower)
            .cloned()
            .collect();
        for key in matched {
            self.touch(&key);
            self.conditional.remove(&key);
            if self.arrays.get(&key) != Some(&ArrayState::Empty) {
                self.set_known(&key, ArrayState::MaybeEmpty);
            }
        }
        self.derived_from.retain(|k, (src, _)| {
            !k.eq_ignore_ascii_case(&lower) && !src.eq_ignore_ascii_case(&lower)
        });
        self.conditional.retain(|_, conditions| {
            conditions.retain(|cond| !cond.vars().any(|v| v.eq_ignore_ascii_case(&lower)));
            !conditions.is_empty()
        });
    }

    pub fn invalidate_ci(&mut self, ci_empties: &FxHashSet<String>) {
        if ci_empties.is_empty() {
            return;
        }
        let matched: Vec<String> = self
            .arrays
            .keys()
            .filter(|k| ci_empties.contains(&k.to_ascii_lowercase()))
            .cloned()
            .collect();
        for key in matched {
            if self.arrays.get(&key) != Some(&ArrayState::Empty) {
                self.arrays.insert(key.clone(), ArrayState::MaybeEmpty);
            }
            self.unanalyzable.remove(&key);
            self.guarded_maybe.remove(&key);
            self.conditional.remove(&key);
        }
        self.derived_from.retain(|k, (src, _)| {
            !ci_empties.contains(&k.to_ascii_lowercase())
                && !ci_empties.contains(&src.to_ascii_lowercase())
        });
        self.conditional.retain(|_, conditions| {
            conditions.retain(|cond| {
                !cond
                    .vars()
                    .any(|v| ci_empties.contains(&v.to_ascii_lowercase()))
            });
            !conditions.is_empty()
        });
    }

    pub fn record_condition(&mut self, name: &str, cond: Condition) {
        if !self.arrays.get(name).is_some_and(|s| s.is_nonempty()) {
            let entry = self.conditional.entry(name.to_owned()).or_default();
            if !entry.contains(&cond) {
                entry.push(cond);
            }
        }
    }

    pub fn promote_condition(&mut self, cond: &Condition) {
        let matched: Vec<String> = self
            .conditional
            .iter()
            .filter(|(_, conditions)| conditions.contains(cond))
            .map(|(name, _)| name.clone())
            .collect();
        for name in matched {
            self.unanalyzable.remove(&name);
            self.guarded_maybe.remove(&name);
            self.arrays.insert(name, ArrayState::Nonempty);
        }
    }

    pub fn nonempty_under(&self, cond: &Condition) -> Vec<String> {
        let mut names: Vec<String> = self.true_arrays().into_iter().collect();
        for (name, conditions) in &self.conditional {
            if conditions.contains(cond) && !names.contains(name) {
                names.push(name.clone());
            }
        }
        names
    }

    pub(in super::super) fn invalidate_condition_var(&mut self, name: &str) {
        self.conditional.retain(|_, conditions| {
            conditions.retain(|cond| !cond.references(name));
            !conditions.is_empty()
        });
    }

    pub fn keep_exit_findings_under_exhaustion(&mut self, exit: &Self) {
        let proven: Vec<String> = exit
            .arrays
            .iter()
            .filter(|(_, state)| state.is_nonempty())
            .map(|(name, _)| name.clone())
            .collect();
        for (name, &reason) in &exit.unanalyzable {
            self.guarded_maybe.remove(name);
            self.conditional.remove(name);
            self.arrays.remove(name);
            self.unanalyzable.entry(name.clone()).or_insert(reason);
        }
        for name in proven {
            if self.arrays.get(&name) == Some(&ArrayState::Nonempty) {
                continue;
            }
            self.guarded_maybe.remove(&name);
            self.conditional.remove(&name);
            self.arrays.remove(&name);
            self.unanalyzable
                .entry(name)
                .or_insert(super::UnanalyzableReason::LoopWidening);
        }
    }
}
