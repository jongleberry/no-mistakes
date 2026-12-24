//! Scope exits: bodies deferred to the end of a scope and the states that reach it.
use super::super::model::StmtIr;
use super::control::{eval_block, finish_scope, Engine, FlowState};
use super::state::HandleTarget;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A body that runs when its scope exits.
#[derive(Clone)]
pub(super) struct Deferred {
    body: Rc<[StmtIr]>,
    /// The checkouts it can end when only some paths registered it. `None` means every path did.
    ends: Option<BTreeSet<usize>>,
}

impl Deferred {
    pub(super) fn new(body: &Rc<[StmtIr]>) -> Self {
        Self {
            body: Rc::clone(body),
            ends: None,
        }
    }

    fn can_end(&self, id: usize) -> bool {
        self.ends.as_ref().is_none_or(|ids| ids.contains(&id))
    }
}

/// The deferred bodies of the current scope.
#[derive(Clone, Default)]
pub(super) struct Deferrals {
    pub(super) pending: Vec<Deferred>,
    /// Whether one of them is running. There an undeclared name is no evidence of a pool.
    pub(super) running: bool,
    /// Names that the return leaving the scope leaves nil, such as Go's `err`.
    pub(super) returns_nil: BTreeSet<String>,
    /// The checkouts that a deferred body released on some path.
    pub(super) released: BTreeSet<usize>,
}

/// The deferred bodies and held checkouts of one path into a join.
pub(super) type Path<'a, H> = (&'a [Deferred], &'a BTreeMap<usize, H>);

/// Keeps a body that only one path registered, limited to the checkouts it ends on every path
/// that holds them.
pub(super) fn join_deferred<H>(a: Path<'_, H>, b: Path<'_, H>) -> Vec<Deferred> {
    let shared =
        a.0.iter()
            .zip(b.0)
            .take_while(|(x, y)| Rc::ptr_eq(&x.body, &y.body))
            .count();
    let pairs = a.0[..shared].iter().zip(&b.0[..shared]);
    let both = pairs.map(|(x, y)| (Some(x), Some(y)));
    let only_a = a.0[shared..].iter().map(|x| (Some(x), None));
    let only_b = b.0[shared..].iter().map(|y| (None, Some(y)));
    both.chain(only_a)
        .chain(only_b)
        .filter_map(|(x, y)| {
            let body = Rc::clone(&x.or(y)?.body);
            let ends_on = |entry: Option<&Deferred>, held: &BTreeMap<usize, H>, id: usize| {
                !held.contains_key(&id) || entry.is_some_and(|e| e.can_end(id))
            };
            let on_every_path = [x, y]
                .iter()
                .all(|entry| entry.is_some_and(|e| e.ends.is_none()));
            let ids = a.1.keys().chain(b.1.keys()).copied();
            let ends = (!on_every_path).then(|| {
                ids.filter(|&id| ends_on(x, a.1, id) && ends_on(y, b.1, id))
                    .collect()
            });
            Some(Deferred { body, ends })
        })
        .collect()
}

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

/// Evaluates a release in a deferred body, and notes the checkouts that it ends.
pub(super) fn note_release<S: FlowState, T>(st: &mut S, step: impl FnOnce(&mut S) -> T) -> T {
    let before: Vec<_> = st.held_mut().keys().copied().collect();
    let out = step(st);
    for id in before {
        if !st.held_mut().contains_key(&id) {
            st.deferred_mut().released.insert(id);
        }
    }
    out
}

/// Runs the pending bodies of the current scope, last registered first. A release that depends on
/// a condition is taken to run before the bodies that follow, but not before the code after the
/// scope.
pub(super) fn run_deferred<E: Engine>(engine: &mut E, st: &mut E::S) {
    let outer = std::mem::replace(&mut st.deferred_mut().running, true);
    let pending = std::mem::take(&mut st.deferred_mut().pending);
    let nil = std::mem::take(&mut st.deferred_mut().returns_nil);
    let mut undecided = BTreeMap::new();
    for entry in pending.into_iter().rev() {
        st.deferred_mut().returns_nil.clone_from(&nil);
        if matches!(entry.body[..], [StmtIr::Release { .. }]) {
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
            for id in std::mem::take(&mut st.deferred_mut().released) {
                let held = entry.can_end(id).then(|| st.held_mut().remove(&id));
                undecided.extend(held.flatten().map(|checkout| (id, checkout)));
            }
        }
    }
    st.held_mut().append(&mut undecided);
    st.deferred_mut().returns_nil.clear();
    st.deferred_mut().running = outer;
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
