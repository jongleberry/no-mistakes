//! Which pool a name or a checkout refers to.
use super::super::model::SCOPED;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PoolTarget {
    Pools(BTreeSet<usize>),
    Opaque(usize),
    Uncertain,
}

pub(super) fn pools_overlap(a: &PoolTarget, b: &PoolTarget) -> Option<bool> {
    match (a, b) {
        (PoolTarget::Pools(x), PoolTarget::Pools(y)) => Some(!x.is_disjoint(y)),
        (PoolTarget::Opaque(x), PoolTarget::Opaque(y)) if x == y => Some(true),
        _ => None,
    }
}

pub(super) fn join_pool(a: &PoolTarget, b: &PoolTarget) -> PoolTarget {
    match (a, b) {
        (PoolTarget::Pools(x), PoolTarget::Pools(y)) => {
            PoolTarget::Pools(x.union(y).copied().collect())
        }
        (PoolTarget::Opaque(x), PoolTarget::Opaque(y)) if x == y => PoolTarget::Opaque(*x),
        _ => PoolTarget::Uncertain,
    }
}

/// Joins what two paths know. A scoped variable that one path lacks keeps its pool, because only
/// the path that declared it can still use it, in a deferred function.
pub(super) fn join_pools(
    mut a: BTreeMap<String, PoolTarget>,
    mut b: BTreeMap<String, PoolTarget>,
) -> BTreeMap<String, PoolTarget> {
    for (name, pool) in &mut a {
        *pool = match b.remove(name) {
            Some(other) => join_pool(pool, &other),
            None => known_on_one_path(name, pool.clone()),
        };
    }
    for (name, pool) in b {
        let pool = known_on_one_path(&name, pool);
        a.insert(name, pool);
    }
    a
}

fn known_on_one_path(name: &str, pool: PoolTarget) -> PoolTarget {
    if name.contains(SCOPED) {
        pool
    } else {
        PoolTarget::Uncertain
    }
}
