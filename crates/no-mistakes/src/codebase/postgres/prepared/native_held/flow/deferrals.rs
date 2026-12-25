//! Bodies deferred to the end of a scope, and how two paths into a join combine them.
use super::super::model::StmtIr;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

/// A body that runs when its scope exits.
#[derive(Clone)]
pub(super) struct Deferred {
    pub(super) body: Rc<[StmtIr]>,
    /// The checkouts it can end when only some paths registered it. `None` means every path did.
    pub(super) ends: Option<BTreeSet<usize>>,
}

impl Deferred {
    pub(super) fn new(body: &Rc<[StmtIr]>) -> Self {
        Self {
            body: Rc::clone(body),
            ends: None,
        }
    }

    pub(super) fn can_end(&self, id: usize) -> bool {
        self.ends.as_ref().is_none_or(|ids| ids.contains(&id))
    }
}

/// The deferred bodies of the current scope, and what is known about the path that reaches them.
#[derive(Clone, Default)]
pub(super) struct Deferrals {
    pub(super) pending: Vec<Deferred>,
    /// Whether one of them is running. There an undeclared name is no evidence of a pool.
    pub(super) running: bool,
    /// For each goroutine around the current statement, the checkouts held when it started.
    pub(super) outside: Vec<BTreeSet<usize>>,
    /// Names that the return leaving the scope leaves nil, such as Go's `err`.
    pub(super) returns_nil: BTreeSet<String>,
    /// The checkouts that a deferred body released on some path.
    pub(super) released: BTreeSet<usize>,
    /// The checkouts that may have failed or ended already, or that no name in the code stands for.
    pub(super) unsure: BTreeSet<usize>,
    /// The checkouts that have no tracked name, escaped into a field, literal or closure, or
    /// reached a `MaybeAbsent` branch on this path. After a join, also those that each path
    /// holding them has here, in `handed` or in `given_back`.
    pub(super) uncertain: BTreeSet<usize>,
    /// The Go checkouts that a call received and may have given back.
    pub(super) handed: BTreeSet<usize>,
    /// The Go checkouts that a helper gave back on every path that still holds them here.
    pub(super) given_back: BTreeSet<usize>,
    /// The error types that the handlers an error went past would have taken, for each checkout.
    pub(super) passed: BTreeMap<usize, BTreeSet<String>>,
}

impl Deferrals {
    pub(super) fn mark_uncertain(&mut self, id: usize) {
        self.unsure.insert(id);
        self.uncertain.insert(id);
    }
}

/// The deferred bodies and held checkouts of one path into a join.
type Path<'a, H> = (&'a [Deferred], &'a BTreeMap<usize, H>);

/// Joins two paths. Only a type that both of them went past counts for a checkout they share.
pub(super) fn join_deferrals<H>(
    (a, a_held): (Deferrals, &BTreeMap<usize, H>),
    (b, b_held): (&Deferrals, &BTreeMap<usize, H>),
) -> Deferrals {
    let types_on = |path: &Deferrals, held: &BTreeMap<usize, H>, id: usize| {
        let types = path.passed.get(&id).cloned().unwrap_or_default();
        held.contains_key(&id).then_some(types)
    };
    let ids: BTreeSet<_> = a.passed.keys().chain(b.passed.keys()).copied().collect();
    let passed = ids.into_iter().filter_map(|id| {
        let types = match (types_on(&a, a_held, id), types_on(b, b_held, id)) {
            (Some(x), Some(y)) => &x & &y,
            (x, y) => x.or(y)?,
        };
        Some((id, types))
    });
    // Only what is true on every path that still holds a checkout counts after the join.
    let on_both = |noted: fn(&Deferrals) -> BTreeSet<usize>| {
        let holds = |path: &Deferrals, held: &BTreeMap<usize, H>, id: &usize| {
            !held.contains_key(id) || noted(path).contains(id)
        };
        let either = &noted(&a) | &noted(b);
        let both = either.into_iter();
        both.filter(|id| holds(&a, a_held, id) && holds(b, b_held, id))
            .collect::<BTreeSet<usize>>()
    };
    Deferrals {
        handed: on_both(|path| &path.handed | &path.given_back),
        given_back: on_both(|path| path.given_back.clone()),
        uncertain: on_both(|path| &(&path.uncertain | &path.handed) | &path.given_back),
        passed: passed.collect(),
        pending: join_deferred((&a.pending, a_held), (&b.pending, b_held)),
        released: &a.released | &b.released,
        unsure: &a.unsure | &b.unsure,
        ..a
    }
}

/// Keeps a body that only one path registered, limited to the checkouts it ends on every path
/// that holds them.
fn join_deferred<H>(a: Path<'_, H>, b: Path<'_, H>) -> Vec<Deferred> {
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
