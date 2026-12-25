//! Control-flow evaluation shared by direct and helper-summary flow.
use super::super::model::{NativeLang, StmtIr};
use super::branch::eval_branch;
use super::deferrals::{Deferrals, Deferred};
use super::exits::{leave_scope, merge_opt_state, note_release, run_deferred, targets};
use super::outcome::Before;
pub(super) use super::outcome::{fall_through, finish_scope, FlowOut};
use super::raised::raised_before;
use super::state::HandleTarget;
use std::collections::{BTreeMap, BTreeSet};

pub(super) trait FlowState: Clone {
    type Checkout: Clone;
    fn join_states(a: Self, b: Self) -> Self;
    fn held_mut(&mut self) -> &mut BTreeMap<usize, Self::Checkout>;
    fn handles_mut(&mut self) -> &mut BTreeMap<String, HandleTarget>;
    fn deferred_mut(&mut self) -> &mut Deferrals;
}

/// Collects the states an error can carry out of a statement. `None` when no handler needs them.
pub(super) type Throws<'a, S> = Option<&'a mut Option<S>>;

#[derive(Clone)]
pub(super) struct Mode {
    pub(super) lang: NativeLang,
    /// The checkouts held when the running handlers and `finally` bodies began. A call there is
    /// taken to succeed until it has released them.
    pub(super) settled: BTreeSet<usize>,
    /// The settled checkouts that were still held at such a call.
    pub(super) assumed: BTreeSet<usize>,
    /// The checkouts held at a point where nothing shows whether an error can leave, each with the
    /// error types that the handlers around every such point would have taken.
    pub(super) undecided: BTreeMap<usize, BTreeSet<String>>,
    /// Whether the error being followed is one that Python's `except Exception` does not take.
    pub(super) cancelled: bool,
}

impl Mode {
    pub(super) fn new(lang: NativeLang) -> Self {
        Self {
            lang,
            settled: BTreeSet::new(),
            assumed: BTreeSet::new(),
            undecided: BTreeMap::new(),
            cancelled: false,
        }
    }
}

pub(super) trait Engine {
    type S: FlowState;
    fn mode(&mut self) -> &mut Mode;
    /// Drops what `run` reports or records.
    fn without_findings<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> R;
    /// Evaluates a statement that `eval_stmt` does not handle for every engine.
    fn step(
        &mut self,
        stmt: &StmtIr,
        st: &mut Self::S,
        scoped_checkouts: &mut Vec<usize>,
        throws: Throws<'_, Self::S>,
    ) -> FlowOut<Self::S>;
}

pub(super) fn eval_block<E: Engine>(
    engine: &mut E,
    stmts: &[StmtIr],
    st: &mut E::S,
    runs_defers: bool,
    mut throws: Throws<'_, E::S>,
) -> FlowOut<E::S> {
    let mut scoped = Vec::new();
    let outer_deferred = runs_defers.then(|| std::mem::take(&mut st.deferred_mut().pending));
    let mut out = FlowOut::normal();
    for stmt in stmts {
        let track = throws.is_some();
        let mut raised = track
            .then(|| raised_before(engine.mode(), stmt, st))
            .flatten();
        let before = track
            .then(|| Before::nested(engine.mode(), stmt, st))
            .flatten();
        let mut step = eval_stmt(engine, stmt, st, &mut scoped, track.then_some(&mut raised));
        if let (Some(acc), Some(mut state)) = (throws.as_deref_mut(), raised) {
            leave_scope(engine, &mut state, &scoped, outer_deferred.as_ref());
            merge_opt_state(acc, Some(state));
        }
        if track {
            out.see_inside(engine.mode(), before);
            for state in std::iter::once(&mut *st).chain(&mut step.returns) {
                out.see(engine.mode(), state);
            }
        }
        merge_opt_state(&mut out.returns, step.returns);
        if !step.fell_through {
            out.fell_through = false;
            break;
        }
    }
    out.seen.retain(|id| !scoped.contains(id));
    if let Some(state) = &mut out.undecided {
        state.held_mut().retain(|id, _| !scoped.contains(id));
    }
    if out.fell_through {
        leave_scope(engine, st, &scoped, outer_deferred.as_ref());
    }
    if let Some(ret) = &mut out.returns {
        leave_scope(engine, ret, &scoped, outer_deferred.as_ref());
    }
    out
}

fn eval_stmt<E: Engine>(
    engine: &mut E,
    stmt: &StmtIr,
    st: &mut E::S,
    scoped_checkouts: &mut Vec<usize>,
    throws: Throws<'_, E::S>,
) -> FlowOut<E::S> {
    match stmt {
        StmtIr::MayThrow | StmtIr::Undecided => FlowOut::normal(),
        StmtIr::MaybeAbsent { handle } => {
            for id in targets(st, handle) {
                st.deferred_mut().mark_uncertain(id);
            }
            FlowOut::normal()
        }
        StmtIr::Escaped { handle } => {
            for id in targets(st, handle) {
                st.deferred_mut().uncertain.insert(id);
            }
            FlowOut::normal()
        }
        StmtIr::Absent { handle } => {
            if let Some(HandleTarget::Exact(id)) = st.handles_mut().get(handle).copied() {
                st.held_mut().remove(&id);
            }
            FlowOut::normal()
        }
        StmtIr::ReturnsNil { names } => {
            st.deferred_mut().returns_nil.clone_from(names);
            FlowOut::normal()
        }
        StmtIr::GoroutineStart => {
            let held = st.held_mut().keys().copied().collect();
            st.deferred_mut().outside.push(held);
            FlowOut::normal()
        }
        StmtIr::GoroutineEnd => {
            st.deferred_mut().outside.pop();
            FlowOut::normal()
        }
        StmtIr::Defer { body } => {
            st.deferred_mut().pending.push(Deferred::new(body));
            FlowOut::normal()
        }
        // The enclosing `try` already has the state that the error carries.
        StmtIr::Throw if throws.is_some() => fall_through(None, None, st),
        StmtIr::Throw | StmtIr::Return => {
            let mut returned = st.clone();
            run_deferred(engine, &mut returned);
            fall_through(None, Some(returned), st)
        }
        StmtIr::Block {
            body,
            runs_defers,
            propagates_return,
        } => {
            let before = (!propagates_return).then(|| st.clone());
            let out = eval_block(engine, body, st, *runs_defers, throws);
            match before {
                // A closure that always throws says nothing about the code after it.
                Some(before) if !out.fell_through && out.returns.is_none() => {
                    *st = before;
                    FlowOut::normal()
                }
                _ => finish_scope(out, *propagates_return, st),
            }
        }
        StmtIr::Branch { arms, exhaustive } => eval_branch(engine, arms, *exhaustive, st, throws),
        StmtIr::Try { .. } => super::try_stmt::eval_try(engine, stmt, st, throws),
        _ => {
            note_release(st, stmt);
            engine.step(stmt, st, scoped_checkouts, throws)
        }
    }
}
