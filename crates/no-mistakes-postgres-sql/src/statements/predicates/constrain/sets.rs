use super::{Cols, MAX_DEFERRED_CLAUSES};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Clause {
    Proven,
    JoinScoped(Vec<usize>, BTreeSet<String>),
    Deferred(bool, BTreeSet<String>),
}

pub(super) fn union(mut left: Cols, right: Cols) -> Cols {
    left.never_true |= right.never_true;
    for (name, proven) in right.null_columns {
        *left.null_columns.entry(name).or_default() |= proven;
    }
    left.proven.extend(right.proven);
    left.pending.extend(right.pending);
    left.pending.retain(|name| !left.proven.contains(name));
    merge_map(&mut left.deferred, right.deferred, &left.proven);
    merge_map(&mut left.join_scoped, right.join_scoped, &left.proven);
    left.uncertain_unqualified
        .extend(right.uncertain_unqualified);
    left.uncertain_unqualified
        .retain(|name| !left.proven.contains(name));
    left
}

fn merge_map<K: Ord>(
    target_map: &mut BTreeMap<String, BTreeSet<K>>,
    source_map: BTreeMap<String, BTreeSet<K>>,
    proven: &BTreeSet<String>,
) {
    for (name, clauses) in source_map {
        if proven.contains(&name) {
            continue;
        }
        let target = target_map.entry(name).or_default();
        for clause in clauses {
            if target.len() >= MAX_DEFERRED_CLAUSES {
                break;
            }
            target.insert(clause);
        }
    }
    target_map.retain(|name, _| !proven.contains(name));
}

pub(super) fn intersect(left: Cols, right: Cols) -> Cols {
    let mut proven = BTreeSet::new();
    let mut pending = BTreeSet::new();
    let mut deferred = BTreeMap::new();
    let mut join_scoped = BTreeMap::new();
    let all_left: BTreeSet<&str> = left
        .proven
        .iter()
        .chain(&left.pending)
        .chain(left.deferred.keys())
        .chain(left.join_scoped.keys())
        .map(String::as_str)
        .collect();
    for name in all_left {
        let left_clauses = clauses_for(&left, name);
        let right_clauses = clauses_for(&right, name);
        if left_clauses.is_empty() || right_clauses.is_empty() {
            continue;
        }
        let mut combined = BTreeSet::new();
        for l in &left_clauses {
            for r in &right_clauses {
                if combined.len() >= MAX_DEFERRED_CLAUSES {
                    break;
                }
                combined.insert(intersect_pair(l.clone(), r.clone()));
            }
        }
        for clause in combined {
            match clause {
                Clause::Proven => {
                    proven.insert(name.to_owned());
                }
                Clause::JoinScoped(peers, idents) => {
                    join_scoped
                        .entry(name.to_owned())
                        .or_insert_with(BTreeSet::new)
                        .insert((peers, idents));
                }
                Clause::Deferred(false, idents) if idents.is_empty() => {
                    pending.insert(name.to_owned());
                }
                Clause::Deferred(qual, idents) => {
                    deferred
                        .entry(name.to_owned())
                        .or_insert_with(BTreeSet::new)
                        .insert((qual, idents));
                }
            }
        }
    }
    let has_any = |cols: &Cols, name: &str| {
        cols.proven.contains(name) || cols.uncertain_unqualified.contains(name)
    };
    let uncertain_unqualified = left
        .uncertain_unqualified
        .iter()
        .filter(|name| !proven.contains(*name) && has_any(&right, name))
        .chain(
            right
                .uncertain_unqualified
                .iter()
                .filter(|name| !proven.contains(*name) && has_any(&left, name)),
        )
        .cloned()
        .collect();
    Cols {
        never_true: left.never_true && right.never_true,
        null_columns: match (left.never_true, right.never_true) {
            (true, _) => right.null_columns,
            (_, true) => left.null_columns,
            _ => left
                .null_columns
                .into_iter()
                .filter_map(|(name, proven)| {
                    right
                        .null_columns
                        .get(&name)
                        .map(|other| (name, proven && *other))
                })
                .collect(),
        },
        proven,
        pending,
        deferred,
        join_scoped,
        uncertain_unqualified,
    }
}

fn intersect_pair(left: Clause, right: Clause) -> Clause {
    match (left, right) {
        (Clause::Proven, other) | (other, Clause::Proven) => other,
        (Clause::JoinScoped(p1, mut i1), Clause::JoinScoped(p2, i2)) => {
            let mut merged: BTreeSet<usize> = p1.into_iter().collect();
            merged.extend(p2);
            i1.extend(i2);
            Clause::JoinScoped(merged.into_iter().collect(), i1)
        }
        (Clause::JoinScoped(peers, mut i1), Clause::Deferred(true, i2))
        | (Clause::Deferred(true, i2), Clause::JoinScoped(peers, mut i1)) => {
            i1.extend(i2);
            Clause::JoinScoped(peers, i1)
        }
        (Clause::JoinScoped(_, mut i1), Clause::Deferred(false, i2))
        | (Clause::Deferred(false, i2), Clause::JoinScoped(_, mut i1)) => {
            i1.extend(i2);
            Clause::Deferred(false, i1)
        }
        (Clause::Deferred(q1, mut i1), Clause::Deferred(q2, i2)) => {
            i1.extend(i2);
            Clause::Deferred(q1 && q2, i1)
        }
    }
}

fn clauses_for(cols: &Cols, name: &str) -> Vec<Clause> {
    if cols.proven.contains(name) {
        return vec![Clause::Proven];
    }
    let mut out = Vec::new();
    if cols.pending.contains(name) {
        out.push(Clause::Deferred(false, BTreeSet::new()));
    }
    if let Some(clauses) = cols.deferred.get(name) {
        out.extend(
            clauses
                .iter()
                .map(|(q, idents)| Clause::Deferred(*q, idents.clone())),
        );
    }
    if let Some(clauses) = cols.join_scoped.get(name) {
        out.extend(
            clauses
                .iter()
                .map(|(peers, idents)| Clause::JoinScoped(peers.clone(), idents.clone())),
        );
    }
    out
}
