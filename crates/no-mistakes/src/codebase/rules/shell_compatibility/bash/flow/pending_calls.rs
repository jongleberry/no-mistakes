use super::{
    super::{
        super::{
            lex::{assignment, Word},
            read_targets::targets,
        },
        case_unset::CaseUnsetCtx,
        frames::{Frame, PendingCall},
        state::ArrayState,
        write_sets::WriteSets,
    },
    Flow,
};
use crate::fx::FxHashSet;

const MAX_PENDING_CALL_STEPS: usize = 256;

impl<'a> Flow<'a> {
    pub(super) fn record_pending_call(
        &mut self,
        index: usize,
        raw_words: &[Word<'_>],
        words: &[&Word<'_>],
        conditional: bool,
        write_sets: &WriteSets,
    ) {
        let Some(Frame::Group(group)) = self
            .frames
            .iter_mut()
            .rev()
            .find(|f| matches!(f, Frame::Group(g) if g.isolated))
            .filter(|f| matches!(f, Frame::Group(g) if g.function.is_some()))
        else {
            return;
        };
        let target = targets(raw_words)
            .and_then(|t| t.callback.flatten())
            .map(|cb| (cb, true))
            .or_else(|| {
                words
                    .iter()
                    .copied()
                    .find(|w| assignment(w.raw).is_none())
                    .map(|w| (w.raw.to_owned(), false))
            });
        let Some((callee, is_cb)) = target.filter(|(c, _)| {
            write_sets.is_known_function(c)
                && (!self.active_functions.contains_key(c.as_str())
                    || self.fn_pending_calls.contains_key(c.as_str()))
        }) else {
            return;
        };
        group.pending_calls.push(PendingCall {
            callee,
            conditional: conditional || is_cb,
            call_index: index,
            end_index: index,
            shadowed_locals: self.state.may_locals.clone(),
        });
    }

    pub(super) fn apply_function_call(&mut self, called: &str, conditional: bool, write_sets: &WriteSets) {
        let (mut visited, blocked, mut budget) =
            (FxHashSet::default(), FxHashSet::default(), MAX_PENDING_CALL_STEPS);
        self.apply_function_call_inner(called, conditional, write_sets, &blocked, (&mut visited, &mut budget));
    }

    fn apply_function_call_inner(
        &mut self,
        called: &str,
        conditional: bool,
        write_sets: &WriteSets,
        blocked_nonempty: &FxHashSet<String>,
        (visited, budget): (&mut FxHashSet<String>, &mut usize),
    ) {
        if *budget == 0 {
            self.state.record_dynamic_unset();
            return;
        }
        *budget -= 1;
        if !visited.insert(called.to_owned()) {
            return;
        }
        let own_nonempty = self.fn_nonempty.get(called).cloned();
        let own_enabled = self.fn_nounset.get(called) == Some(&true);
        let own_idx = self.active_functions.get(called).copied();
        for name in own_nonempty.iter().flatten() {
            if !blocked_nonempty.contains(name) {
                self.state.set_known(name, ArrayState::Nonempty);
            }
        }
        if !conditional {
            for name in self.fn_must_empty.get(called).into_iter().flatten() {
                self.state.set_known(name, ArrayState::Empty);
            }
        }
        if self.fn_loop_jumps.contains(called) {
            self.record_loop_jump(None, true);
            self.record_loop_jump(None, false);
        }
        if let Some(&active) = self.fn_nounset.get(called) {
            self.state.set_nounset(active);
        }
        if self.fn_dynamic_unsets.contains(called) {
            self.unset_dynamic_functions();
        }
        if let Some(unsets) = self.fn_unsets.get(called).cloned() {
            let call_cond = conditional || self.in_conditional_frame();
            for (name, must_unset) in unsets {
                self.unset_function_name(&name, call_cond || !must_unset);
            }
        }
        for call in self.fn_pending_calls.get(called).cloned().into_iter().flatten() {
            self.apply_pending_call(
                &call,
                conditional,
                (own_idx, own_nonempty.as_ref()),
                write_sets,
                blocked_nonempty,
                (visited, budget),
            );
        }
        if own_enabled {
            self.state.set_nounset(true);
        }
        visited.remove(called);
    }

    fn apply_pending_call(
        &mut self,
        call: &PendingCall,
        conditional: bool,
        (own_idx, own_nonempty): (Option<usize>, Option<&FxHashSet<String>>),
        write_sets: &WriteSets,
        blocked_nonempty: &FxHashSet<String>,
        (visited, budget): (&mut FxHashSet<String>, &mut usize),
    ) {
        let Some(&callee_idx) = self.active_functions.get(call.callee.as_str()) else {
            return;
        };
        let mut child_blocked = blocked_nonempty.clone();
        child_blocked.extend(call.shadowed_locals.iter().cloned());
        if let Some(idx) = own_idx {
            for name in write_sets.empties(idx) {
                if write_sets.emptied_in_range(name, call.call_index + 1, call.end_index) {
                    child_blocked.insert(name.clone());
                }
            }
        }
        let eff_cond =
            conditional || call.conditional || self.fn_redirected.contains(call.callee.as_str());
        let saved = eff_cond.then(|| self.state.clone());
        let touches = write_sets.touches(callee_idx);
        for name in touches {
            self.frames.invalidate(name);
        }
        let empties = write_sets.empties(callee_idx);
        self.state.invalidate(empties, touches);
        self.state.invalidate_ci(write_sets.ci_empties(callee_idx));
        if write_sets.has_dynamic_unset(callee_idx) {
            self.state.record_dynamic_unset();
        }
        self.apply_function_call_inner(
            &call.callee,
            eff_cond,
            write_sets,
            &child_blocked,
            (visited, budget),
        );
        if let Some(nonempty) = own_nonempty {
            for name in empties {
                if nonempty.contains(name)
                    && write_sets.touched_in_range(name, call.call_index + 1, call.end_index)
                    && !write_sets.emptied_in_range(name, call.call_index + 1, call.end_index)
                {
                    self.state.set_known(name, ArrayState::Nonempty);
                }
            }
        }
        if let Some(mut merged) = saved {
            merged.merge(&self.state);
            self.state = merged;
        }
    }
}
