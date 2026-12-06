use super::{Cols, MAX_DEFERRED_CLAUSES};
use std::collections::{BTreeMap, BTreeSet};

type Clause = (bool, BTreeSet<String>);

pub(super) fn union(mut left: Cols, right: Cols) -> Cols {
    left.proven.extend(right.proven);
    left.pending.extend(right.pending);
    left.pending.retain(|name| !left.proven.contains(name));
    for (name, clauses) in right.deferred {
        if left.proven.contains(&name) {
            continue;
        }
        let target = left.deferred.entry(name).or_default();
        for clause in clauses {
            if target.len() >= MAX_DEFERRED_CLAUSES {
                break;
            }
            target.insert(clause);
        }
    }
    left.deferred.retain(|name, _| !left.proven.contains(name));
    left.uncertain_unqualified
        .extend(right.uncertain_unqualified);
    left.uncertain_unqualified
        .retain(|name| !left.proven.contains(name));
    left
}

pub(super) fn intersect(left: Cols, right: Cols) -> Cols {
    let mut proven = BTreeSet::new();
    let mut pending = BTreeSet::new();
    let mut deferred = BTreeMap::new();
    let all_left: BTreeSet<&str> = left
        .proven
        .iter()
        .chain(&left.pending)
        .chain(left.deferred.keys())
        .map(String::as_str)
        .collect();
    for name in all_left {
        let left_clauses = clauses_for(&left, name);
        let right_clauses = clauses_for(&right, name);
        if left_clauses.is_empty() || right_clauses.is_empty() {
            continue;
        }
        if left.proven.contains(name) && right.proven.contains(name) {
            proven.insert(name.to_owned());
            continue;
        }
        let mut combined: BTreeSet<Clause> = BTreeSet::new();
        for (ql, rl) in &left_clauses {
            for (qr, rr) in &right_clauses {
                let mut idents = rl.clone();
                idents.extend(rr.iter().cloned());
                let qualified = *ql && *qr;
                if !qualified && idents.is_empty() {
                    pending.insert(name.to_owned());
                    continue;
                }
                if combined.len() >= MAX_DEFERRED_CLAUSES {
                    break;
                }
                combined.insert((qualified, idents));
            }
        }
        if !combined.is_empty() {
            deferred.insert(name.to_owned(), combined);
        }
    }
    let has_any = |cols: &Cols, name: &str| {
        cols.proven.contains(name)
            || cols.pending.contains(name)
            || cols.uncertain_unqualified.contains(name)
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
        proven,
        pending,
        deferred,
        uncertain_unqualified,
    }
}

fn clauses_for(cols: &Cols, name: &str) -> Vec<Clause> {
    if cols.proven.contains(name) {
        return vec![(true, BTreeSet::new())];
    }
    let mut out = Vec::new();
    if cols.pending.contains(name) {
        out.push((false, BTreeSet::new()));
    }
    if let Some(clauses) = cols.deferred.get(name) {
        out.extend(clauses.iter().cloned());
    }
    out
}
