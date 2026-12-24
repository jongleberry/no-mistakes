//! Which pool a name or a checkout refers to.
use std::collections::BTreeSet;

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
