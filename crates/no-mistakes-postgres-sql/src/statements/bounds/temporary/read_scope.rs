use super::{view_relations, SqlBoundQuery, SqlViewReads, State, TemporaryRelations};
use crate::statement_facts::SqlPossibleTemporary;
use sqlparser::ast::Statement;

impl TemporaryRelations {
    // Transaction and savepoint snapshots restore this set with the search path.
    // Final replay may have discarded a mutation visible to a read before rollback.
    pub(in crate::statements) fn track_pending_ddl(&mut self, statement: &Statement) {
        use sqlparser::ast::{AlterTableOperation, RenameTableNameKind};
        if self.transaction.is_none() {
            return;
        }
        let mut record = |name| {
            self.state
                .pending_ddl
                .insert(super::state::key(&super::sql_name(name)));
        };
        match statement {
            Statement::AlterTable(table) => {
                record(&table.name);
                for operation in &table.operations {
                    if let AlterTableOperation::RenameTable { table_name } = operation {
                        let (RenameTableNameKind::To(name) | RenameTableNameKind::As(name)) =
                            table_name;
                        record(name);
                    }
                }
            }
            Statement::CreateTable(table) => record(&table.name),
            Statement::Drop { names, .. } => names.iter().for_each(record),
            _ => {}
        }
    }

    pub(in crate::statements) fn count_relation(&self, name: String) -> Option<String> {
        if self.state.pending_ddl.contains(&super::state::key(&name)) {
            return None;
        }
        if crate::decoded_parts(&name).len() != 1 {
            return Some(name);
        }
        // Only the first explicit schema can be used without proving the
        // absence of a shadow in every preceding namespace.
        if let Some(path) = &self.state.search_path {
            let schema = crate::idents::relation_part_key(path.first()?);
            return Some(format!("{schema}.{name}"));
        }
        self.state.temp_first.then_some(name)
    }

    pub(in crate::statements) fn for_catalog_reads() -> Self {
        Self {
            state: State {
                retain_uncertain_shadows: true,
                ..State::default()
            },
            ..Self::default()
        }
    }

    pub(in crate::statements) fn possible_temporary(
        &self,
        name: &str,
    ) -> Option<SqlPossibleTemporary> {
        if self.state.relations.is_empty() {
            return None;
        }
        self.state.possible_temporary(name)
    }

    /// Relation names are enough to track temporary view lifetimes without a row-bound projection.
    pub(in crate::statements) fn view_relation_reads(
        &self,
        statement: &Statement,
    ) -> Option<SqlViewReads> {
        let Statement::CreateView(view) = statement else {
            return None;
        };
        Some(SqlViewReads {
            query: SqlBoundQuery::default(),
            names: view_relations::names(&view.query),
        })
    }
}
