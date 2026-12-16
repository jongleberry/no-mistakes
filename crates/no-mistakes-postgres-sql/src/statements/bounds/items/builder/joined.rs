use super::{Builder, Condition};
use sqlparser::ast::{JoinOperator, TableAlias, TableFactor, TableWithJoins};

impl Builder<'_> {
    pub(super) fn hide_join(
        &mut self,
        first: usize,
        join: &TableWithJoins,
        alias: &Option<TableAlias>,
    ) {
        let Some(name) = super::super::alias_key(alias) else {
            return;
        };
        // A flat cross product concatenates its inputs without merging or renaming columns.
        let plain = super::super::alias_columns(alias).is_empty()
            && !matches!(join.relation, TableFactor::NestedJoin { .. })
            && join.joins.iter().all(|j| {
                matches!(
                    j.join_operator,
                    JoinOperator::CrossJoin(sqlparser::ast::JoinConstraint::None)
                ) && !matches!(j.relation, TableFactor::NestedJoin { .. })
            })
            && self.items[first..]
                .iter()
                .all(|item| item.column_aliases.is_empty());
        self.conditions
            .push(Condition::Hide(first..self.items.len(), name, plain));
    }
}
