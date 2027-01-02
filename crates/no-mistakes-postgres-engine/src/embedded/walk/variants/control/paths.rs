use super::{ScopeVisitor, Snapshot};

use super::Recovered;

// An unreachable arm retains its entry state so only actual writes count as changes.
fn compatible(value: &Recovered, paths: &[Vec<(u64, u32)>]) -> bool {
    paths.is_empty()
        || value.choices.is_empty()
        || paths.iter().any(|path| {
            !value.choices.iter().any(|(id, arm)| {
                path.iter()
                    .any(|(other, choice)| id == other && arm != choice)
            })
        })
}

pub(super) fn reachable(values: &[Recovered], paths: &[Vec<(u64, u32)>]) -> Vec<Recovered> {
    let mut kept = values
        .iter()
        .filter(|value| compatible(value, paths))
        .cloned()
        .collect::<Vec<_>>();
    invalidate_filtered(&mut kept, values.len());
    kept
}

// A repeated decision can select a combination pruned earlier. The
// surviving arm alone cannot describe what was appended on the other arm.
fn invalidate_filtered(kept: &mut [Recovered], previous: usize) {
    if kept.len() != previous {
        for value in kept {
            value.lookup = Default::default();
        }
    }
}

// The omitted arm of a logical expression owns the last use of the entry snapshot.
pub(super) fn restrict(mut snapshot: Snapshot, paths: &[Vec<(u64, u32)>]) -> Snapshot {
    for values in snapshot
        .scopes
        .iter_mut()
        .flat_map(|scope| scope.values_mut())
    {
        let previous = values.len();
        values.retain(|value| compatible(value, paths));
        invalidate_filtered(values, previous);
    }
    snapshot
}

pub(super) fn taken(left: &[Vec<(u64, u32)>], right: &[Vec<(u64, u32)>]) -> Option<bool> {
    match (left.is_empty(), right.is_empty()) {
        (false, true) => Some(true),
        (true, false) => Some(false),
        _ => None,
    }
}

pub(in crate::embedded::walk) fn branch_paths(
    paths: &[Vec<(u64, u32)>],
    id: u64,
    arm: u32,
) -> Vec<Vec<(u64, u32)>> {
    paths
        .iter()
        .filter(|path| {
            !path
                .iter()
                .any(|(other, choice)| *other == id && *choice != arm)
        })
        .map(|path| {
            let mut path = path.clone();
            if !path.contains(&(id, arm)) {
                path.push((id, arm));
            }
            path
        })
        .collect()
}

pub(in crate::embedded::walk::variants) fn changed_paths(
    visitor: &mut ScopeVisitor<'_>,
    snapshot: &Snapshot,
    other: &Snapshot,
    paths: &[Vec<(u64, u32)>],
) -> Snapshot {
    visitor.variant_paths = paths.to_vec();
    let scopes = snapshot
        .scopes
        .iter()
        .zip(&other.scopes)
        .map(|(scope, other)| {
            scope
                .iter()
                .filter_map(|(name, values)| {
                    let values = if Some(values) == other.get(name) {
                        values.clone()
                    } else {
                        visitor.with_variant_paths(values.clone())?
                    };
                    Some((name.clone(), values))
                })
                .collect()
        })
        .collect();
    Snapshot {
        scopes,
        outputs: snapshot.outputs.clone(),
        given: snapshot.given.clone(),
    }
}
