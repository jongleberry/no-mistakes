use super::super::super::input::Operand;
use super::{
    explicit_names, right_columns, LeftDependencies, RowDependencies, SqlViewKeyCondition,
};

pub(in super::super) fn match_dependencies(
    left: &LeftDependencies,
    right: &Operand,
    natural_right: Option<&super::super::JoinColumns>,
) -> RowDependencies {
    let mut matched = RowDependencies::default();
    for (column, (left, left_absence)) in left {
        if let Some(layout) =
            natural_right.filter(|layout| !explicit_names(layout).any(|name| name == column))
        {
            for presence in right_columns(layout, column, true) {
                matched.extend(
                    left.iter()
                        .cloned()
                        .map(|dep| dep.guarded(std::slice::from_ref(&presence))),
                );
            }
        } else {
            matched.extend(left.iter().cloned());
        }
        let right_values = right
            .dependencies
            .iter()
            .flat_map(|output| output.for_column(Some(column)))
            .chain(
                right
                    .merged_value_dependencies
                    .get(column)
                    .into_iter()
                    .flatten(),
            );
        if natural_right.is_some() && !left_absence.is_empty() {
            let right_values: Vec<_> = right_values.collect();
            for condition in left_absence {
                if let SqlViewKeyCondition::Column { peer, column, .. } = condition {
                    let presence = SqlViewKeyCondition::Column {
                        peer: peer.clone(),
                        column: column.clone(),
                        present: true,
                    };
                    matched.extend(
                        right_values
                            .iter()
                            .map(|dep| (*dep).clone().guarded(std::slice::from_ref(&presence))),
                    );
                }
            }
        } else {
            matched.extend(right_values.cloned());
        }
    }
    matched
}
