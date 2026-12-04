use super::super::{
    lateral::{LateralDependencies, RowDependencies, RowDependency},
    Scope,
};
use super::JoinOutput;
use crate::fx::FxHashSet;
use crate::idents::ident_key;
use crate::statements::keyed_lookups::{
    join::join_constraint, table::derived_columns, view_uses::key::using_columns,
};
use sqlparser::ast::{JoinConstraint, TableAlias, TableFactor, TableWithJoins};
use std::sync::Arc;

impl JoinOutput {
    pub(in crate::statements::keyed_lookups::view_uses) fn exposes(&self, column: &str) -> bool {
        self.known_columns.contains(column) || self.explicit_aliases.contains(column)
    }

    pub(in super::super) fn column_dependencies<'a>(
        &'a self,
        column: Option<&'a str>,
    ) -> impl Iterator<Item = RowDependency> + 'a {
        let merged = column.and_then(|column| self.merged_using.get(column));
        let possible_input = merged.is_none_or(|sources| super::super::catalog_only(sources))
            && column.is_none_or(|column| !self.known_columns.contains(column));
        let retained = column
            .into_iter()
            .zip(merged)
            .flat_map(|(column, sources)| {
                sources.iter().map(move |source| {
                    let presence = source.column_presence(column);
                    RowDependency::from(source.index).guarded(presence.as_slice())
                })
            });
        let ordinary = possible_input
            .then_some(self.physical_inputs.iter())
            .into_iter()
            .flatten()
            .filter_map(move |input| {
                let index = input.candidate?;
                let presence = column
                    .filter(|_| !self.renamed)
                    .map(|column| input.column_condition(column, true));
                Some(RowDependency::from(index).guarded(presence.as_slice()))
            });
        retained.chain(ordinary)
    }
}

pub(super) fn join_aliases(
    alias: &TableAlias,
    renames_columns: bool,
    inner: &Scope,
) -> FxHashSet<String> {
    if renames_columns {
        alias
            .columns
            .iter()
            .map(|column| ident_key(&column.name))
            .collect()
    } else {
        inner
            .join_outputs
            .values()
            .flat_map(|output| output.explicit_aliases.iter().cloned())
            .collect()
    }
}

pub(super) fn joined_dependencies(
    scope: &Scope,
    renamed: bool,
    dependencies: RowDependencies,
) -> Option<Arc<LateralDependencies>> {
    (!dependencies.is_empty()).then(|| {
        let cross_join = !renamed
            && !scope.row_selecting_join
            && scope
                .join_outputs
                .values()
                .all(|output| !output.opaque_input);
        Arc::new(if cross_join {
            LateralDependencies::cross_join(scope, dependencies)
        } else {
            LateralDependencies::whole(dependencies)
        })
    })
}

pub(super) fn joined_columns(table: &TableWithJoins) -> Option<Vec<String>> {
    let mut left = factor_columns(&table.relation)?;
    for join in &table.joins {
        let right = factor_columns(&join.relation)?;
        let constraint = join_constraint(&join.join_operator);
        let merged: Vec<_> = if matches!(constraint, Some(JoinConstraint::Natural)) {
            left.iter()
                .filter(|column| right.contains(column))
                .cloned()
                .collect()
        } else {
            using_columns(constraint).collect()
        };
        left.retain(|column| !merged.contains(column));
        left.extend(right.into_iter().filter(|column| !merged.contains(column)));
        if !merged.is_empty() {
            left.splice(..0, merged);
        }
    }
    Some(left)
}

fn factor_columns(factor: &TableFactor) -> Option<Vec<String>> {
    let TableFactor::NestedJoin {
        table_with_joins,
        alias,
    } = factor
    else {
        return derived_columns(factor);
    };
    rename_columns(joined_columns(table_with_joins)?, alias.as_ref())
}

pub(super) fn rename_columns(
    mut columns: Vec<String>,
    alias: Option<&TableAlias>,
) -> Option<Vec<String>> {
    if let Some(alias) = alias {
        if alias.columns.len() > columns.len() {
            return None;
        }
        for (column, alias) in columns.iter_mut().zip(&alias.columns) {
            *column = ident_key(&alias.name);
        }
    }
    Some(columns)
}
