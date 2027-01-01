//! Which pool a name or a checkout refers to.
use super::super::model::SCOPED;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum PoolTarget {
    Pools(BTreeSet<usize>),
    Opaque(usize),
    /// The pool of a hidden variable, read through the new one, whose value is unknown.
    Unproven(Box<PoolTarget>),
    Uncertain,
}

impl PoolTarget {
    pub(super) fn unproven(self) -> Self {
        match self {
            Self::Unproven(_) | Self::Uncertain => self,
            known => Self::Unproven(Box::new(known)),
        }
    }

    /// Whether both stand for one and the same pool.
    pub(super) fn is_same_single(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Pools(x), Self::Pools(y)) => y.len() == 1 && x == y,
            (Self::Opaque(x), Self::Opaque(y)) => x == y,
            (Self::Unproven(x), Self::Unproven(y)) => x.is_same_single(y),
            _ => false,
        }
    }
}

pub(super) fn pools_overlap(a: &PoolTarget, b: &PoolTarget) -> Option<bool> {
    match (a, b) {
        (PoolTarget::Pools(x), PoolTarget::Pools(y)) => Some(!x.is_disjoint(y)),
        (PoolTarget::Opaque(x), PoolTarget::Opaque(y)) if x == y => Some(true),
        (PoolTarget::Unproven(x), y) | (y, PoolTarget::Unproven(x)) => {
            pools_overlap(x, y).filter(|same| !same)
        }
        _ => None,
    }
}

pub(super) fn join_pool(a: &PoolTarget, b: &PoolTarget) -> PoolTarget {
    match (a, b) {
        (PoolTarget::Pools(x), PoolTarget::Pools(y)) => {
            PoolTarget::Pools(x.union(y).copied().collect())
        }
        (PoolTarget::Opaque(x), PoolTarget::Opaque(y)) if x == y => PoolTarget::Opaque(*x),
        (PoolTarget::Unproven(x), y) | (y, PoolTarget::Unproven(x)) => join_pool(x, y).unproven(),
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
