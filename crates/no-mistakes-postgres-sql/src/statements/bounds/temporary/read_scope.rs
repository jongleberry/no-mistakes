use super::{view_relations, SqlBoundQuery, SqlViewReads, State, TemporaryRelations};
use crate::idents::ident_key;
use crate::statement_facts::{PendingChange, SqlPossibleTemporary};
use sqlparser::ast::Statement;

impl TemporaryRelations {
    // Final replay may have discarded a mutation visible to a read before rollback.
    pub(in crate::statements) fn track_pending_ddl(&mut self, statement: &Statement) {
        use sqlparser::ast::{AlterTableOperation, RenameTableNameKind};
        if self.transaction.is_none() {
            self.track_parents(statement);
            return;
        }
        let recursive = !matches!(statement, Statement::AlterTable(table) if table.only);
        let mut record = |name,
                          inherited: Option<String>,
                          column: Option<String>,
                          boolean: Option<bool>,
                          renamed_from| {
            let name = crate::idents::object_name_identity(name);
            let temp = self.possible_temporary(&name);
            if temp
                .as_ref()
                .is_some_and(|t| !t.uncertain_lifetime && t.earlier_schemas.is_empty())
            {
                return Some("pg_temp".to_owned());
            }
            let resolved = if inherited.is_none() && temp.is_none() {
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
                _ => inherited,
            };
            if let Some(table) = parts.last() {
                let pending = &mut self.state.pending_ddl;
                std::sync::Arc::make_mut(&mut pending.changes).push(PendingChange {
                    table: table.clone(),
                    schema: schema.clone(),
                    // Table identity changes cannot alter descendants' column types.
                    recursive: (recursive && column.is_some()).then(|| pending.parents.clone()),
                    column,
                    renamed_from,
                    path: (!self.state.unknown_path)
                        .then(|| self.state.search_path.clone().unwrap_or_default()),
                    presence: pending.presence.clone(),
                    boolean: boolean.filter(|_| temp.is_none()),
                });
            }
            schema
        };
        match statement {
            Statement::AlterTable(table) => {
                use sqlparser::ast::AlterColumnOperation::SetDataType;
                use AlterTableOperation as Op;
                for operation in &table.operations {
                    match operation {
                        Op::AlterColumn {
                            column_name,
                            op: SetDataType { data_type, .. },
                        } => {
                            record(
                                &table.name,
                                None,
                                Some(ident_key(column_name)),
                                boolean_type(data_type),
                                None,
                            );
                        }
                        Op::AddColumn {
                            column_def,
                            if_not_exists,
                            ..
                        } => {
                            let boolean = if *if_not_exists {
                                None
                            } else {
                                boolean_type(&column_def.data_type)
                            };
                            record(
                                &table.name,
                                None,
                                Some(ident_key(&column_def.name)),
                                boolean,
                                None,
                            );
                        }
                        Op::DropColumn { column_names, .. } => {
                            for column in column_names {
                                record(&table.name, None, Some(ident_key(column)), None, None);
                            }
                        }
                        Op::RenameColumn {
                            old_column_name,
                            new_column_name,
                        } => {
                            record(
                                &table.name,
                                None,
                                Some(ident_key(new_column_name)),
                                None,
                                Some(ident_key(old_column_name)),
                            );
                        }
                        Op::RenameTable { table_name } => {
                            let owner = record(&table.name, None, None, None, None);
                            let (RenameTableNameKind::To(name) | RenameTableNameKind::As(name)) =
                                table_name;
                            record(name, owner, None, None, None);
                        }
                        // Defaults, nullability and constraints leave the argument type intact.
                        _ => {}
                    }
                }
            }
            Statement::CreateTable(table) => {
                record(&table.name, None, None, None, None);
            }
            Statement::Drop {
                names,
                object_type: sqlparser::ast::ObjectType::Table,
                ..
            } => {
                for name in names {
                    record(name, None, None, None, None);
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

fn boolean_type(ty: &sqlparser::ast::DataType) -> Option<bool> {
    use sqlparser::ast::DataType;
    use DataType::{Bool, Boolean, Custom};
    (!matches!(ty, Custom(..))).then_some(matches!(ty, Boolean | Bool))
}
