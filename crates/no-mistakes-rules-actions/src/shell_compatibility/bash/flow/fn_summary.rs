use super::{
    super::{
        frames::{Frame, Group, PendingCall},
        write_sets::WriteSets,
    },
    Flow,
};
use rustc_hash::{FxHashMap, FxHashSet};

#[derive(Clone)]
pub(in super::super) struct FnSummaries<'a> {
    pub(super) seen: FxHashMap<&'a str, usize>,
    pub(super) live: FxHashMap<&'a str, usize>,
    pub(super) redefined: FxHashSet<&'a str>,
    pub(super) active: FxHashMap<&'a str, usize>,
    pub(super) isolated_deferred: FxHashMap<&'a str, usize>,
    pub(super) exits: FxHashSet<&'a str>,
    pub(super) nonempty: FxHashMap<&'a str, FxHashSet<String>>,
    pub(super) must_empty: FxHashMap<&'a str, FxHashSet<String>>,
    pub(super) loop_jumps: FxHashSet<&'a str>,
    pub(super) nounset: FxHashMap<&'a str, bool>,
    pub(super) redirected: FxHashSet<&'a str>,
    pub(super) unsets: FxHashMap<&'a str, FxHashMap<String, bool>>,
    pub(super) dynamic_unsets: FxHashSet<&'a str>,
    pub(super) pending_calls: FxHashMap<&'a str, Vec<PendingCall>>,
}

impl<'a> Flow<'a> {
    pub(super) fn snapshot_fns(&self) -> FnSummaries<'a> {
        FnSummaries {
            seen: self.seen_functions.clone(),
            live: self.live_functions.clone(),
            redefined: self.redefined_functions.clone(),
            active: self.active_functions.clone(),
            isolated_deferred: self.isolated_deferred.clone(),
            exits: self.fn_exits.clone(),
            nonempty: self.fn_nonempty.clone(),
            must_empty: self.fn_must_empty.clone(),
            loop_jumps: self.fn_loop_jumps.clone(),
            nounset: self.fn_nounset.clone(),
            redirected: self.fn_redirected.clone(),
            unsets: self.fn_unsets.clone(),
            dynamic_unsets: self.fn_dynamic_unsets.clone(),
            pending_calls: self.fn_pending_calls.clone(),
        }
    }

    pub(super) fn restore_fns(&mut self, saved: FnSummaries<'a>) {
        self.seen_functions = saved.seen;
        self.live_functions = saved.live;
        self.redefined_functions = saved.redefined;
        self.active_functions = saved.active;
        self.isolated_deferred = saved.isolated_deferred;
        self.fn_exits = saved.exits;
        self.fn_nonempty = saved.nonempty;
        self.fn_must_empty = saved.must_empty;
        self.fn_loop_jumps = saved.loop_jumps;
        self.fn_nounset = saved.nounset;
        self.fn_redirected = saved.redirected;
        self.fn_unsets = saved.unsets;
        self.fn_dynamic_unsets = saved.dynamic_unsets;
        self.fn_pending_calls = saved.pending_calls;
    }

    pub(super) fn in_conditional_frame(&self) -> bool {
        self.frames
            .iter()
            .rev()
            .take_while(|f| !matches!(f, Frame::Group(g) if g.isolated))
            .any(|f| !matches!(f, Frame::Group(g) if !g.optional))
    }

    pub(super) fn record_function_summary(
        &mut self,
        name: &'a str,
        group: &Group<'a>,
        close_index: usize,
        def_redirected: bool,
        write_sets: &WriteSets,
    ) {
        self.active_functions.insert(name, group.open_index);
        let summary = group.function_summary(
            &self.state,
            write_sets.touches(group.open_index),
            write_sets.locals(group.open_index),
        );
        if summary.exits && !def_redirected {
            self.fn_exits.insert(name);
            self.fn_nonempty.remove(name);
            self.fn_must_empty.remove(name);
            self.fn_nounset.remove(name);
        } else {
            self.fn_exits.remove(name);
            if summary.nonempty.is_empty() {
                self.fn_nonempty.remove(name);
            } else {
                self.fn_nonempty.insert(name, summary.nonempty);
            }
            if summary.must_empty.is_empty() {
                self.fn_must_empty.remove(name);
            } else {
                self.fn_must_empty.insert(name, summary.must_empty);
            }
            if let Some(active) = summary.nounset {
                self.fn_nounset.insert(name, active);
            } else {
                self.fn_nounset.remove(name);
            }
        }
        if group.escapes_loop {
            self.fn_loop_jumps.insert(name);
        } else {
            self.fn_loop_jumps.remove(name);
        }
        if def_redirected {
            self.fn_redirected.insert(name);
        } else {
            self.fn_redirected.remove(name);
        }
        if group.unset_fns.is_empty() {
            self.fn_unsets.remove(name);
        } else {
            self.fn_unsets.insert(name, group.unset_fns.clone());
        }
        if group.dynamic_fn_unset {
            self.fn_dynamic_unsets.insert(name);
        } else {
            self.fn_dynamic_unsets.remove(name);
        }
        if group.pending_calls.is_empty() {
            self.fn_pending_calls.remove(name);
        } else {
            let calls = group
                .pending_calls
                .iter()
                .cloned()
                .map(|mut call| {
                    call.end_index = close_index;
                    let end_revision = self.state.nounset_revision;
                    // A fallthrough that enables nounset is enough for a possible warning.
                    call.end_nounset_revision =
                        if summary.nounset == Some(true) && !group.leave.is_leaving() {
                            end_revision
                        } else {
                            group
                                .first_return_nounset_revision
                                .map_or(end_revision, |revision| revision.min(end_revision))
                        };
                    call
                })
                .collect();
            self.fn_pending_calls.insert(name, calls);
        }
    }
}
