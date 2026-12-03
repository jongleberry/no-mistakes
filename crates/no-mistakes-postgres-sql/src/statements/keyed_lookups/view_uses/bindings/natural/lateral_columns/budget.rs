use super::super::super::lateral::{RowDependencies, RowDependency};
use crate::fx::FxHashMap;
use crate::statement_facts::SqlViewKeyCondition;

const MAX_ALTERNATIVES_PER_CANDIDATE: usize = 32;

pub(super) fn bound_alternatives(mut dependencies: RowDependencies) -> RowDependencies {
    dependencies.retain(|dependency| {
        !dependency
            .conditions
            .windows(2)
            .any(|pair| contradictory(&pair[0], &pair[1]))
    });
    if dependencies.len() <= MAX_ALTERNATIVES_PER_CANDIDATE {
        return dependencies;
    }
    let mut by_candidate: FxHashMap<_, Vec<RowDependency>> = FxHashMap::default();
    for dependency in dependencies {
        let alternatives = by_candidate.entry(dependency.index).or_default();
        if alternatives.len() <= MAX_ALTERNATIVES_PER_CANDIDATE || dependency.conditions.is_empty()
        {
            alternatives.push(dependency);
        }
    }
    by_candidate
        .into_iter()
        .flat_map(|(index, mut alternatives)| {
            if alternatives.len() > MAX_ALTERNATIVES_PER_CANDIDATE {
                alternatives.retain(|dependency| dependency.conditions.is_empty());
                alternatives
                    .push(RowDependency::from(index).guarded(&[SqlViewKeyCondition::Unknown]));
            }
            alternatives
        })
        .collect()
}

fn contradictory(left: &SqlViewKeyCondition, right: &SqlViewKeyCondition) -> bool {
    matches!(
        (left, right),
        (
            SqlViewKeyCondition::Column { peer, column, present: false },
            SqlViewKeyCondition::Column { peer: other_peer, column: other_column, present: true },
        ) if peer == other_peer && column == other_column
    ) || matches!(
        (left, right),
        (SqlViewKeyCondition::Schema(left), SqlViewKeyCondition::Schema(right))
            if left.relation == right.relation
                && left.matches_default_schema != right.matches_default_schema
    )
}

#[cfg(test)]
mod tests;
