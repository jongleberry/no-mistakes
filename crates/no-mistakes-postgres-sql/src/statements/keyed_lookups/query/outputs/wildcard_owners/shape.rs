use crate::idents::ident_key;
use crate::statements::keyed_lookups::{
    join::join_constraint,
    table::{derived_columns, factor_alias},
};
use sqlparser::ast::{JoinConstraint, TableFactor};

#[derive(Clone)]
pub(super) struct Layout {
    pub(super) columns: Vec<String>,
    pub(super) complete: bool,
}

pub(super) fn factor_layout(factor: &TableFactor) -> Layout {
    if let Some(columns) = derived_columns(factor) {
        return Layout {
            columns,
            complete: true,
        };
    }
    let aliases = factor_alias(factor)
        .into_iter()
        .flat_map(|alias| &alias.columns)
        .map(|column| ident_key(&column.name));
    let TableFactor::NestedJoin {
        table_with_joins, ..
    } = factor
    else {
        return Layout {
            columns: aliases.collect(),
            complete: false,
        };
    };
    let mut layout = factor_layout(&table_with_joins.relation);
    for join in &table_with_joins.joins {
        let peer = factor_layout(&join.relation);
        layout.columns.extend(peer.columns);
        layout.complete &= peer.complete
            && matches!(
                join_constraint(&join.join_operator),
                None | Some(JoinConstraint::None | JoinConstraint::On(_))
            );
    }
    if layout.complete {
        for (column, alias) in layout.columns.iter_mut().zip(aliases) {
            *column = alias;
        }
    } else {
        let renamed: Vec<_> = aliases.collect();
        if !renamed.is_empty() {
            layout.columns = renamed;
        }
    }
    layout
}
