use super::{
    branch_frame::Branch,
    case_frame::Case,
    guard::{Guard, Leave},
    loop_frame::Repeat,
    state::{ArrayState, State},
};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) enum Frame<'a> {
    If(Box<Branch<'a>>),
    Case(Box<Case>),
    Repeat(Box<Repeat<'a>>),
    Group(Box<Group<'a>>),
}

pub(super) fn has_dead_arm(frames: &[Frame<'_>]) -> bool {
    frames.iter().any(|frame| match frame {
        Frame::Case(case) => case.arm_is_dead(),
        Frame::If(branch) => branch.arm_is_dead(),
        _ => false,
    })
}

#[derive(Clone)]
pub(super) struct PendingCall {
    pub callee: String,
    pub conditional: bool,
    pub call_index: usize,
    pub line: usize,
    pub end_index: usize,
    pub nounset_effect: Option<bool>,
    pub nounset_revision: usize,
    pub end_nounset_revision: usize,
    pub shadowed_locals: FxHashSet<String>,
    pub nonempty_at_call: FxHashSet<String>,
}

pub(super) struct Group<'a> {
    pub open_index: usize,
    pub before: State,
    pub isolated: bool,
    pub optional: bool,
    pub function: Option<&'a str>,
    pub definition_name: Option<&'a str>,
    pub enters_function: bool,
    pub deferred_expansions: super::flow::DeferredExpansions<'a>,
    pub guard: Option<Guard<'a>>,
    pub leave: Leave,
    pub return_true: Option<FxHashSet<String>>,
    pub return_empty: Option<FxHashSet<String>>,
    pub return_nounset: Option<Option<bool>>,
    pub first_return_nounset_revision: Option<usize>,
    pub escapes_loop: bool,
    pub saved_fns: Option<super::flow::FnSummaries<'a>>,
    pub unset_fns: FxHashMap<String, bool>,
    pub dynamic_fn_unset: bool,
    pub pending_calls: Vec<PendingCall>,
}

pub(super) fn merge_nounset_effect(a: Option<bool>, b: Option<bool>) -> Option<bool> {
    match (a, b) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

pub(super) struct FnSummaryResult {
    pub exits: bool,
    pub nonempty: FxHashSet<String>,
    pub must_empty: FxHashSet<String>,
    pub nounset: Option<bool>,
}

impl Group<'_> {
    pub fn record_return(&mut self, state: &State) {
        let current = state.true_arrays();
        if let Some(existing) = &mut self.return_true {
            existing.retain(|name| current.contains(name));
        } else {
            self.return_true = Some(current);
        }
        let empty = state.empty_arrays();
        if let Some(existing) = &mut self.return_empty {
            existing.retain(|name| empty.contains(name));
        } else {
            self.return_empty = Some(empty);
        }
        let revision = state.nounset_revision;
        self.first_return_nounset_revision = Some(
            self.first_return_nounset_revision
                .map_or(revision, |previous| previous.min(revision)),
        );
        self.return_nounset = Some(match self.return_nounset {
            Some(existing) => merge_nounset_effect(existing, state.nounset_effect),
            None => state.nounset_effect,
        });
    }

    pub fn function_summary(
        &self,
        body: &State,
        touches: &FxHashSet<String>,
        locals: &FxHashSet<String>,
    ) -> FnSummaryResult {
        if self.leave == Leave::Exit && self.return_true.is_none() {
            return FnSummaryResult {
                exits: true,
                nonempty: FxHashSet::default(),
                must_empty: FxHashSet::default(),
                nounset: None,
            };
        }
        let mut guaranteed = self.return_true.clone();
        let mut guaranteed_empty = self.return_empty.clone();
        let mut effect = self.return_nounset;
        if !self.leave.is_leaving() {
            let current = body.true_arrays();
            if let Some(existing) = &mut guaranteed {
                existing.retain(|name| current.contains(name));
            } else {
                guaranteed = Some(current);
            }
            let empty = body.empty_arrays();
            if let Some(existing) = &mut guaranteed_empty {
                existing.retain(|name| empty.contains(name));
            } else {
                guaranteed_empty = Some(empty);
            }
            effect = Some(match effect {
                Some(existing) => merge_nounset_effect(existing, body.nounset_effect),
                None => body.nounset_effect,
            });
        }
        let mut nonempty = guaranteed.unwrap_or_default();
        nonempty.retain(|name| touches.contains(name) && !locals.contains(name));
        let mut must_empty = guaranteed_empty.unwrap_or_default();
        must_empty.retain(|name| touches.contains(name) && !locals.contains(name));
        FnSummaryResult {
            exits: false,
            nonempty,
            must_empty,
            nounset: effect.flatten(),
        }
    }

    pub fn finish(mut self, state: &mut State, completes_list: bool, redirected: bool) -> Leave {
        if self.isolated {
            *state = self.before;
            return Leave::None;
        }
        if self.optional || !completes_list || redirected {
            self.before.merge(state);
            *state = self.before;
        }
        if self.leave.is_leaving() && completes_list && !redirected {
            if let Some(guard) = self.guard {
                state.set_known(guard.name, ArrayState::Nonempty);
            }
            return if self.optional {
                Leave::None
            } else {
                self.leave
            };
        }
        Leave::None
    }
}
