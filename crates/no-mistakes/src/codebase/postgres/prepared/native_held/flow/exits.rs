//! Scope exits: bodies deferred to the end of a scope and the states that reach it.
use super::super::model::StmtIr;
use super::control::{eval_block, finish_scope, Engine, FlowState};
use super::deferrals::Deferred;
use super::state::HandleTarget;
use std::collections::BTreeMap;

type Handles<'a, H> = (&'a BTreeMap<String, HandleTarget>, &'a BTreeMap<usize, H>);

/// Keeps a handle that only one path bound, because releasing it cannot leave the other path
/// holding a connection. Handles that differ in any other way become ambiguous.
pub(super) fn join_handles<H>(
    a: Handles<'_, H>,
    b: Handles<'_, H>,
) -> BTreeMap<String, HandleTarget> {
    let names = a.0.keys().chain(b.0.keys());
    names
        .map(|name| {
            let target = match (a.0.get(name), b.0.get(name)) {
                (Some(HandleTarget::Exact(x)), Some(HandleTarget::Exact(y))) if x == y => {
                    HandleTarget::Exact(*x)
                }
                (Some(HandleTarget::Exact(x)), None) if !b.1.contains_key(x) => {
                    HandleTarget::Exact(*x)
                }
                (None, Some(HandleTarget::Exact(y))) if !a.1.contains_key(y) => {
                    HandleTarget::Exact(*y)
                }
                _ => HandleTarget::Ambiguous,
            };
            (name.clone(), target)
        })
        .collect()
}

/// Notes the checkouts that a statement may release. A call that receives a connection may release
/// it. The deferred bodies that follow depend on that, and so does a Go request: see `handoff`.
/// Any other direct call after it is reported.
pub(super) fn note_release<S: FlowState>(st: &mut S, stmt: &StmtIr) {
    match stmt {
        StmtIr::Release { handle, .. } if st.deferred_mut().running => {
            let ids = targets(st, handle);
            st.deferred_mut().released.extend(ids);
        }
        StmtIr::Call(call) => {
            for name in call.passed_names() {
                let ids = targets(st, name);
                st.deferred_mut().unsure.extend(ids);
            }
        }
        StmtIr::Handoff { args } => {
            for name in args {
                let ids = targets(st, name);
                st.deferred_mut().unsure.extend(ids);
            }
        }
        _ => {}
    }
}

/// The checkouts that `handle` can stand for.
pub(super) fn targets<S: FlowState>(st: &mut S, handle: &str) -> Vec<usize> {
    match st.handles_mut().get(handle).copied() {
        Some(HandleTarget::Exact(id)) => vec![id],
        Some(HandleTarget::Ambiguous) => st.held_mut().keys().copied().collect(),
        None => Vec::new(),
    }
}

/// Runs the pending bodies of the current scope, last registered first. A checkout that may have
/// failed, or that a body may have released, counts as ended for the bodies that follow, but not
/// for the code after the scope.
pub(super) fn run_deferred<E: Engine>(engine: &mut E, st: &mut E::S) {
    let outer = std::mem::replace(&mut st.deferred_mut().running, true);
    let pending = std::mem::take(&mut st.deferred_mut().pending);
    let nil = std::mem::take(&mut st.deferred_mut().returns_nil);
    let mut undecided = BTreeMap::new();
    set_aside(st, &mut undecided);
    for entry in pending.into_iter().rev() {
        st.deferred_mut().returns_nil.clone_from(&nil);
        if matches!(
            entry.body[..],
            [StmtIr::Release { .. }] | [StmtIr::Release { .. }, StmtIr::Handoff { .. }]
        ) {
            st.held_mut().append(&mut undecided);
        }
        let before = entry.ends.is_some().then(|| st.held_mut().clone());
        let out = eval_block(engine, &entry.body, st, true, None);
        finish_scope(out, false, st);
        for (id, checkout) in before.into_iter().flatten() {
            if !entry.can_end(id) {
                st.held_mut().entry(id).or_insert(checkout);
            }
        }
        if !outer {
            let mut ids = std::mem::take(&mut st.deferred_mut().released);
            ids.retain(|&id| entry.can_end(id));
            st.deferred_mut().unsure.extend(ids);
        }
        set_aside(st, &mut undecided);
    }
    st.held_mut().append(&mut undecided);
    st.deferred_mut().returns_nil.clear();
    st.deferred_mut().running = outer;
}

fn set_aside<S: FlowState>(st: &mut S, undecided: &mut BTreeMap<usize, S::Checkout>) {
    for id in st.deferred_mut().unsure.clone() {
        undecided.extend(st.held_mut().remove(&id).map(|checkout| (id, checkout)));
    }
}

/// Ends the checkouts scoped to a block, then its deferred bodies when it is a `defer` scope.
pub(super) fn leave_scope<E: Engine>(
    engine: &mut E,
    st: &mut E::S,
    scoped_checkouts: &[usize],
    outer_deferred: Option<&Vec<Deferred>>,
) {
    for id in scoped_checkouts {
        st.held_mut().remove(id);
    }
    if let Some(outer) = outer_deferred {
        run_deferred(engine, st);
        st.deferred_mut().pending.clone_from(outer);
    }
}

/// Ends a scoped checkout on every state that leaves its body, and restores the name it shadowed.
pub(super) fn release_scoped<'a, S: FlowState + 'a>(
    exits: impl IntoIterator<Item = Option<&'a mut S>>,
    id: Option<usize>,
    binding: Option<&String>,
    shadowed: Option<HandleTarget>,
) {
    for st in exits.into_iter().flatten() {
        if let Some(id) = id {
            st.held_mut().remove(&id);
        }
        if let Some(name) = binding {
            st.handles_mut().remove(name);
            if let Some(old) = shadowed {
                st.handles_mut().insert(name.clone(), old);
            }
        }
    }
}

pub(super) fn merge_opt_state<S: FlowState>(dst: &mut Option<S>, src: Option<S>) {
    if let Some(s) = src {
        *dst = Some(match dst.take() {
            None => s,
            Some(acc) => S::join_states(acc, s),
        });
    }
}
