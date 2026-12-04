use super::catalog::visible_cte;
use crate::statements::keyed_lookups::{
    join::{column_name, join_constraint},
    query::cte_scope::CteResolver,
    table::{derived_columns, factor_alias},
};
use crate::{fx::FxHashSet, idents::ident_key};
use sqlparser::ast::{JoinConstraint, TableFactor};

#[derive(Clone)]
pub(super) struct Layout {
    pub(super) columns: Vec<String>,
    pub(super) complete: bool,
}

pub(super) fn factor_layout(factor: &TableFactor, ctes: Option<&dyn CteResolver>) -> Layout {
    if let Some(entry) = ctes.and_then(|ctes| visible_cte(factor, ctes)) {
        let alias = factor_alias(factor);
        let resolved = entry.resolved_columns(alias);
        return Layout {
            complete: resolved.is_some(),
            columns: resolved.unwrap_or_else(|| entry.alias_columns(alias)),
        };
    }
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
    let mut layout = factor_layout(&table_with_joins.relation, ctes);
    for join in &table_with_joins.joins {
        layout.append(
            factor_layout(&join.relation, ctes),
            join_constraint(&join.join_operator),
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

impl Layout {
    fn append(&mut self, peer: Layout, constraint: Option<&JoinConstraint>) {
        let known = self.complete && peer.complete;
        let merged = known
            .then(|| merged_columns(&self.columns, &peer.columns, constraint))
            .flatten();
        match merged {
            Some(mut merged) if !merged.is_empty() => {
                let keys: FxHashSet<_> = merged.iter().cloned().collect();
                merged.extend(
                    self.columns
                        .drain(..)
                        .chain(peer.columns)
                        .filter(|name| !keys.contains(name)),
                );
                self.columns = merged;
            }
            other => {
                self.columns.extend(peer.columns);
                self.complete = other.is_some();
            }
        }
    }
}

fn merged_columns(
    left: &[String],
    right: &[String],
    constraint: Option<&JoinConstraint>,
) -> Option<Vec<String>> {
    match constraint {
        None | Some(JoinConstraint::None | JoinConstraint::On(_)) => Some(Vec::new()),
        Some(JoinConstraint::Using(columns) | JoinConstraint::UsingAlias(columns, _)) => {
            columns.iter().map(column_name).collect()
        }
        Some(JoinConstraint::Natural) => Some(
            left.iter()
                .filter(|name| right.contains(name))
                .cloned()
                .collect(),
        ),
    }
}
