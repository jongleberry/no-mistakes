use crate::idents::{ident_key, object_name_identity, relation_part_key, relation_suffix_key};
use crate::statement_facts::{SqlPossibleTemporary, SqlQueryShape};
use crate::statements::{
    bounds::TemporaryRelations, predicates::base_table, select::uses::columns::bare,
    value::PlaceholderPositions,
};
use sqlparser::ast::{Expr, Select, TableFactor};

#[derive(Clone)]
pub(super) struct Relation {
    table: String,
    pending_ddl: crate::statement_facts::PendingDdl,
    alias: Option<String>,
    possible_temporary: Option<SqlPossibleTemporary>,
}

impl Relation {
    pub(super) fn from_select(
        select: &Select,
        ctes: &[String],
        temporary: &TemporaryRelations,
    ) -> Option<Self> {
        let [from] = select.from.as_slice() else {
            return None;
        };
        let TableFactor::Table {
            name,
            alias,
            args: None,
            ..
        } = &from.relation
        else {
            return None;
        };
        // A join or column alias list can change which column the argument names.
        if !from.joins.is_empty()
            || alias
                .as_ref()
                .is_some_and(|alias| !alias.columns.is_empty())
        {
            return None;
        }
        base_table(name, ctes)?;
        let table = object_name_identity(name);
        let possible_temporary = temporary.possible_temporary(&table);
        let table = if possible_temporary.is_none() {
            temporary.count_relation(table)?
        } else {
            table
        };
        Some(Self {
            pending_ddl: temporary.pending_ddl(),
            possible_temporary,
            table,
            alias: alias
                .as_ref()
                .map(|alias| relation_part_key(&ident_key(&alias.name))),
        })
    }

    pub(super) fn count_column(
        &self,
        argument: &Expr,
        positions: PlaceholderPositions<'_>,
    ) -> Option<SqlQueryShape> {
        let (qualifier, column) = bare(argument, positions)?;
        if qualifier.as_deref().is_some_and(|qualifier| {
            !self.alias.as_deref().map_or_else(
                || qualifier == self.table || qualifier == relation_suffix_key(&self.table),
                |alias| qualifier == alias,
            )
        }) {
            return None;
        }
        Some(SqlQueryShape::CountColumn {
            table: self.table.clone(),
            pending_ddl: self.pending_ddl.clone(),
            column,
            possible_temporary: self.possible_temporary.clone(),
        })
    }
}
