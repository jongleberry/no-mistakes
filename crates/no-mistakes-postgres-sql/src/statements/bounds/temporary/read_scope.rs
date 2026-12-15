use super::{view_relations, SqlBoundQuery, SqlViewReads, State, TemporaryRelations};
use crate::statement_facts::SqlPossibleTemporary;
use sqlparser::ast::Statement;

impl TemporaryRelations {
    // Transaction and savepoint snapshots restore this set with the search path.
    // Final replay may have discarded a mutation visible to a read before rollback.
    pub(in crate::statements) fn track_pending_ddl(&mut self, statement: &Statement) {
        use sqlparser::ast::{AlterTableOperation, RenameTableNameKind};
        if self.transaction.is_none() {
            self.track_parents(statement);
            return;
        }
        let recursive = !matches!(statement, Statement::AlterTable(table) if table.only);
        let mut record = |name, inherited: Option<String>| {
            let name = crate::idents::object_name_identity(name);
            let resolved = if inherited.is_none() && self.possible_temporary(&name).is_none() {
                super::parents::resolve(
                    &self.state.pending_ddl.presence,
                    self.state.search_path.as_deref().unwrap_or_default(),
                    name,
                )
            } else {
                name
            };
            let parts = crate::decoded_parts(&resolved);
            let schema = match parts.as_slice() {
                [.., schema, _] => Some(schema.clone()),
                _ => inherited.or_else(|| self.single_schema()),
            };
            if let Some(table) = parts.last() {
                let pending = &mut self.state.pending_ddl;
                let key = (table.clone(), schema.clone());
                std::sync::Arc::make_mut(&mut pending.direct).insert(key.clone());
                if recursive {
                    std::sync::Arc::make_mut(&mut pending.recursive).insert(key);
                }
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
        self.track_parents(statement);
    }

    pub(in crate::statements) fn pending_ddl(&self) -> crate::statement_facts::PendingDdl {
        let mut pending = self.state.pending_ddl.clone();
        pending.restored_default = self.state.search_path.as_ref().is_some_and(Vec::is_empty);
        pending
    }

    fn single_schema(&self) -> Option<String> {
        match self.state.search_path.as_deref()? {
            [schema] => Some(schema.clone()),
            _ => None,
        }
    }

    pub(in crate::statements) fn count_relation(&self, name: String) -> Option<String> {
        if crate::decoded_parts(&name).len() >= 2 {
            return Some(name);
        }
        // Direct pending mutations are checked after default-path resolution.
        match self.state.search_path.as_deref() {
            Some([schema, ..]) => Some(format!(
                "{}.{name}",
                crate::idents::relation_part_key(schema)
            )),
            _ if self.state.temp_first => Some(name),
            _ => None,
        }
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
