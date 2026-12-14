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
        let mut record = |name, inherited: Option<String>| {
            let parts = crate::decoded_parts(&super::sql_name(name));
            let schema = match parts.as_slice() {
                [.., schema, _] => Some(schema.clone()),
                _ => inherited.or_else(|| self.single_schema()),
            };
            if let Some(table) = parts.last() {
                std::sync::Arc::make_mut(&mut self.state.pending_ddl)
                    .insert((table.clone(), schema.clone()));
            }
            schema
        };
        match statement {
            Statement::AlterTable(table) => {
                let owner = record(&table.name, None);
                for operation in &table.operations {
                    if let AlterTableOperation::RenameTable { table_name } = operation {
                        let (RenameTableNameKind::To(name) | RenameTableNameKind::As(name)) =
                            table_name;
                        record(name, owner.clone());
                    }
                }
            }
            Statement::CreateTable(table) => {
                record(&table.name, None);
            }
            Statement::Drop { names, .. } => {
                for name in names {
                    record(name, None);
                }
            }
            _ => {}
        }
    }

    pub(in crate::statements) fn pending_ddl(&self) -> crate::statement_facts::PendingDdl {
        self.state.pending_ddl.clone()
    }

    fn single_schema(&self) -> Option<String> {
        match self.state.search_path.as_deref()? {
            [schema] => Some(schema.clone()),
            _ => None,
        }
    }

    pub(in crate::statements) fn count_relation(&self, name: String) -> Option<String> {
        let parts = crate::decoded_parts(&name);
        let table = parts.last()?;
        let (qualified, schema) = match parts.as_slice() {
            [.., schema, _] => (name, Some(schema)),
            _ => match &self.state.search_path {
                Some(path) => {
                    let schema = path.first()?;
                    (
                        format!("{}.{name}", crate::idents::relation_part_key(schema)),
                        Some(schema),
                    )
                }
                None if self.state.temp_first => (name, None),
                None => return None,
            },
        };
        // An unknown namespace can overlap any schema of the same relation.
        let pending = self.state.pending_ddl.iter().any(|(relation, owner)| {
            relation == table
                && owner
                    .as_ref()
                    .zip(schema)
                    .is_none_or(|(left, right)| left == right)
        });
        (!pending).then_some(qualified)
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
