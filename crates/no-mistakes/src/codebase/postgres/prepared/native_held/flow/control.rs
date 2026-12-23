//! Control-flow evaluation shared by direct and helper-summary flow.
use super::super::model::{NativeLang, StmtIr};
use super::exits::{leave_scope, merge_opt_state, run_deferred, Deferrals, Deferred};
use super::state::HandleTarget;
use super::try_stmt::may_throw;
use std::collections::BTreeMap;

pub(super) trait FlowState: Clone {
    type Checkout: Clone;
    fn join_states(a: Self, b: Self) -> Self;
    fn held_mut(&mut self) -> &mut BTreeMap<usize, Self::Checkout>;
    fn handles_mut(&mut self) -> &mut BTreeMap<String, HandleTarget>;
    fn deferred_mut(&mut self) -> &mut Deferrals;
}

/// Collects the states an error can carry out of a statement. `None` when no handler needs them.
pub(super) type Throws<'a, S> = Option<&'a mut Option<S>>;

pub(super) struct Mode {
    pub(super) lang: NativeLang,
    /// Whether an error handler or a `finally` body is running.
    pub(super) cleaning_up: bool,
}

pub(super) trait Engine {
    type S: FlowState;
    fn mode(&mut self) -> &mut Mode;
    /// Evaluates a statement that `eval_stmt` does not handle for every engine.
    fn step(
        &mut self,
        stmt: &StmtIr,
        st: &mut Self::S,
        scoped_checkouts: &mut Vec<usize>,
        throws: Throws<'_, Self::S>,
    ) -> FlowOut<Self::S>;
}

pub(super) struct FlowOut<S> {
    pub(super) fell_through: bool,
    pub(super) returns: Option<S>,
}

impl<S: FlowState> FlowOut<S> {
    pub(super) fn normal() -> Self {
        Self {
            fell_through: true,
            returns: None,
        }
    }
}

pub(super) fn finish_scope<S: FlowState>(
    out: FlowOut<S>,
    propagates_return: bool,
    st: &mut S,
) -> FlowOut<S> {
    if propagates_return {
        return out;
    }
    if let Some(ret) = out.returns {
        *st = if out.fell_through {
            S::join_states(st.clone(), ret)
        } else {
            ret
        };
    }
    FlowOut::normal()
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
        let mut raised = (track && may_throw(engine.mode(), stmt)).then(|| st.clone());
        let step = eval_stmt(engine, stmt, st, &mut scoped, track.then_some(&mut raised));
        if let (Some(acc), Some(mut state)) = (throws.as_deref_mut(), raised) {
            leave_scope(engine, &mut state, &scoped, outer_deferred.as_ref());
            merge_opt_state(acc, Some(state));
        }
        merge_opt_state(&mut out.returns, step.returns);
        if !step.fell_through {
            out.fell_through = false;
            break;
        }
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
        StmtIr::MayThrow => FlowOut::normal(),
        StmtIr::Absent { handle } => {
            if let Some(HandleTarget::Exact(id)) = st.handles_mut().get(handle).copied() {
                st.held_mut().remove(&id);
            }
            FlowOut::normal()
        }
        StmtIr::ReturnsSet { name } => {
            st.deferred_mut().returns_set = Some(name.clone());
            FlowOut::normal()
        }
        StmtIr::Defer { body } => {
            st.deferred_mut().pending.push(Deferred::new(body));
            FlowOut::normal()
        }
        // The enclosing `try` already has the state that the error carries.
        StmtIr::Throw if throws.is_some() => FlowOut {
            fell_through: false,
            returns: None,
        },
        StmtIr::Throw | StmtIr::Return => {
            let mut returned = st.clone();
            run_deferred(engine, &mut returned);
            FlowOut {
                fell_through: false,
                returns: Some(returned),
            }
        }
        StmtIr::Block {
            body,
            runs_defers,
            propagates_return,
        } => {
            let out = eval_block(engine, body, st, *runs_defers, throws);
            finish_scope(out, *propagates_return, st)
        }
        StmtIr::Branch { arms, exhaustive } => eval_branch(engine, arms, *exhaustive, st, throws),
        StmtIr::Try { .. } => super::try_stmt::eval_try(engine, stmt, st, throws),
        _ => engine.step(stmt, st, scoped_checkouts, throws),
    }
}

fn eval_branch<E: Engine>(
    engine: &mut E,
    arms: &[Vec<StmtIr>],
    exhaustive: bool,
    st: &mut E::S,
    mut throws: Throws<'_, E::S>,
) -> FlowOut<E::S> {
    let base = st.clone();
    let set = st.deferred_mut().returns_set.clone();
    // An arm that starts with a name absent does not run when the return set that name.
    let runs = |arm: &&Vec<StmtIr>| !matches!(arm.first(), Some(StmtIr::Absent { handle }) if Some(handle) == set.as_ref());
    let mut joined = None;
    let mut returns = None;
    for arm in arms.iter().filter(runs) {
        let mut branch = base.clone();
        let out = eval_block(engine, arm, &mut branch, false, throws.as_deref_mut());
        merge_opt_state(&mut returns, out.returns);
        if out.fell_through {
            merge_opt_state(&mut joined, Some(branch));
        }
    }
    if !exhaustive {
        merge_opt_state(&mut joined, Some(base));
    }
    fall_through(joined, returns, st)
}

pub(super) fn fall_through<S: FlowState>(
    next: Option<S>,
    returns: Option<S>,
    st: &mut S,
) -> FlowOut<S> {
    let fell_through = next.is_some();
    if let Some(next) = next {
        *st = next;
    }
    FlowOut {
        fell_through,
        returns,
    }
}
