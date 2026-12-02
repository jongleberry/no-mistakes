use super::{
    super::super::assign::static_command_name, super::Flow, CallerArrays, Frame, PendingCall,
    WriteSets,
};
use crate::codebase::rules::shell_compatibility::{
    lex::{assignment, Word},
    read_targets::targets,
};
use crate::fx::FxHashSet;

impl Flow<'_> {
    pub(in super::super) fn record_pending_call(
        &mut self,
        index: usize,
        raw_words: &[Word<'_>],
        words: &[&Word<'_>],
        conditional: bool,
        write_sets: &WriteSets,
    ) {
        if super::super::super::frames::has_dead_arm(&self.frames) {
            return;
        }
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
                    .and_then(static_command_name)
                    .map(|name| (name, false))
            });
        let Some((callee, is_cb)) = target.filter(|(c, _)| {
            write_sets.is_known_function(group.open_index, c)
                && ((!self.active_functions.contains_key(c.as_str())
                    && !self.isolated_deferred.contains_key(c.as_str()))
                    || self.fn_pending_calls.contains_key(c.as_str()))
        }) else {
            return;
        };
        let Some(line) = raw_words.first().map(|word| word.line) else {
            return;
        };
        group.pending_calls.push(PendingCall {
            callee,
            conditional: conditional || is_cb,
            call_index: index,
            line,
            end_index: index,
            nounset_effect: self.state.nounset_effect,
            nounset_revision: self.state.nounset_revision,
            end_nounset_revision: self.state.nounset_revision,
            shadowed_locals: self.state.may_locals.clone(),
            nonempty_at_call: self.state.true_arrays(),
        });
    }
}

impl PendingCall {
    pub(super) fn nonempty_on_entry(
        &self,
        caller: &CallerArrays<'_>,
        write_sets: &WriteSets,
    ) -> FxHashSet<String> {
        let mut at_call = self.nonempty_at_call.clone();
        at_call.extend(
            caller
                .at_entry
                .iter()
                .filter(|name| {
                    !self.shadowed_locals.contains(*name)
                        && !caller.index.is_some_and(|start| {
                            write_sets.touched_in_range(name, start + 1, self.call_index)
                        })
                })
                .cloned(),
        );
        at_call
    }
}
