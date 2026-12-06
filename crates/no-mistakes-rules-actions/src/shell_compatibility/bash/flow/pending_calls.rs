use super::{
    super::{
        case_unset::CaseUnsetCtx,
        frames::{Frame, PendingCall},
        state::ArrayState,
        write_sets::WriteSets,
    },
    Flow,
};
use rustc_hash::FxHashSet;

mod collect;

const MAX_PENDING_CALL_STEPS: usize = 256;

struct CallerArrays<'a> {
    index: Option<usize>,
    at_entry: &'a FxHashSet<String>,
    at_exit: Option<&'a FxHashSet<String>>,
}

impl<'a> Flow<'a> {
    pub(super) fn apply_function_call(
        &mut self,
        called: &str,
        conditional: bool,
        write_sets: &WriteSets,
    ) {
        let (mut visited, blocked, mut budget) = (
            FxHashSet::default(),
            FxHashSet::default(),
            MAX_PENDING_CALL_STEPS,
        );
        self.apply_function_call_inner(
            called,
            conditional,
            write_sets,
            &blocked,
            &self.state.true_arrays(),
            (&mut visited, &mut budget),
        );
    }

    fn apply_function_call_inner(
        &mut self,
        called: &str,
        conditional: bool,
        write_sets: &WriteSets,
        blocked_nonempty: &FxHashSet<String>,
        entry_nonempty: &FxHashSet<String>,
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
        let own_effect = self.fn_nounset.get(called).copied();
        let own_idx = self.active_functions.get(called).copied();
        self.record_call_time_expansions(called, write_sets, entry_nonempty);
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
        if self.fn_dynamic_unsets.contains(called) {
            self.unset_dynamic_functions();
        }
        if let Some(unsets) = self.fn_unsets.get(called).cloned() {
            let call_cond = conditional || self.in_conditional_frame();
            for (name, must_unset) in unsets {
                self.unset_function_name(&name, call_cond || !must_unset);
            }
        }
        let mut previous_nounset = (0, None);
        let mut terminal_revision = None;
        for call in self
            .fn_pending_calls
            .get(called)
            .cloned()
            .into_iter()
            .flatten()
        {
            let call_nounset = (call.nounset_revision, call.nounset_effect);
            if call_nounset != previous_nounset {
                if let Some(active) = call.nounset_effect {
                    self.state.set_nounset(active);
                }
            }
            previous_nounset = call_nounset;
            terminal_revision = Some(call.end_nounset_revision);
            self.apply_pending_call(
                &call,
                conditional,
                CallerArrays {
                    index: own_idx,
                    at_entry: entry_nonempty,
                    at_exit: own_nonempty.as_ref(),
                },
                write_sets,
                blocked_nonempty,
                (visited, budget),
            );
        }
        if terminal_revision.is_none_or(|revision| revision > previous_nounset.0)
            || (own_effect == Some(true) && previous_nounset.1 != own_effect)
        {
            if let Some(active) = own_effect {
                self.state.set_nounset(active);
            }
        }
        visited.remove(called);
    }

    fn apply_pending_call(
        &mut self,
        call: &PendingCall,
        conditional: bool,
        caller: CallerArrays<'_>,
        write_sets: &WriteSets,
        blocked_nonempty: &FxHashSet<String>,
        (visited, budget): (&mut FxHashSet<String>, &mut usize),
    ) {
        let at_call = call.nonempty_on_entry(&caller, write_sets);
        let Some(&callee_idx) = self.active_functions.get(call.callee.as_str()) else {
            self.record_call_time_expansions(&call.callee, write_sets, &at_call);
            return;
        };
        if write_sets.function_may_define_nested_function(callee_idx) {
            self.report_nested_function_definition(call.line, &call.callee);
        }
        let mut child_blocked = blocked_nonempty.clone();
        child_blocked.extend(call.shadowed_locals.iter().cloned());
        if let Some(idx) = caller.index {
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
        if write_sets.has_dynamic_scalar(callee_idx) {
            self.state
                .apply_arithmetic_write(None, |name| self.frames.invalidate_arithmetic(name));
        }
        if write_sets.has_dynamic_unset(callee_idx) {
            self.state.record_dynamic_unset();
        }
        self.apply_function_call_inner(
            &call.callee,
            eff_cond,
            write_sets,
            &child_blocked,
            &at_call,
            (visited, budget),
        );
        if let Some(nonempty) = caller.at_exit {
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
