mod types;
use super::TemporaryRelations;
use crate::idents::ident_key;
use crate::statement_facts::{ColumnAction, PendingChange};
use sqlparser::ast::Statement;
use types::{boolean_type, copied_columns};
use ColumnAction::{Drop, GuardedAdd, Other, RenameSource};
impl TemporaryRelations {
    pub(in crate::statements) fn track_pending_ddl(
        &mut self,
        statement: &Statement,
        tokens: &[sqlparser::tokenizer::TokenWithSpan],
        incomplete_history: bool,
    ) {
        use sqlparser::ast::{AlterTableOperation, RenameTableNameKind};
        if self.blocked_rename(statement) {
            return;
        }
        let start = self.state.pending_ddl.changes.len();
        let mut guarded_create = false;
        let creates_table = matches!(statement, Statement::CreateTable(_));
        if let Statement::CreateTable(table) = statement {
            if table.temporary || super::temporary_name(&table.name) {
                return;
            }
            if table.if_not_exists {
                let name = types::create_name(&table.name, self.state.search_path.as_deref());
                use crate::statement_facts::SqlRelationPresence as Presence;
                match self.state.pending_ddl.presence.get(&name) {
                    Some(Presence::Absent | Presence::RenameCandidate) => guarded_create = true,
                    _ => return self.track_parents(statement),
                }
            }
        }
        let recursive = matches!(statement, Statement::AlterTable(table) if !table.only);
        let mut record = |name,
                          inherited: Option<String>,
                          column: Option<String>,
                          boolean: Option<bool>,
                          renamed_from: Option<String>,
                          action: ColumnAction| {
            let name = crate::idents::object_name_identity(name);
            let temp = (!creates_table)
                .then(|| self.possible_temporary(&name))
                .flatten();
            if temp
                .as_ref()
                .is_some_and(|t| !t.uncertain_lifetime && t.earlier_schemas.is_empty())
            {
                return Some("pg_temp".to_owned());
            }
            let destination = column.is_none() && renamed_from.is_some();
            let resolved =
                if !creates_table && !destination && inherited.is_none() && temp.is_none() {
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
                let copy = types::bare_copy(&action);
                let copy_temporary = copy.and_then(|n| self.possible_temporary(n)).map(Box::new);
                let target = (creates_table && schema.is_none() && self.state.unknown_path)
                    .then_some(resolved.as_str());
                let pending = &mut self.state.pending_ddl;
                std::sync::Arc::make_mut(&mut pending.changes).push(PendingChange {
                    creates_table,
                    incomplete_history,
                    guarded_create_start: guarded_create.then_some(start),
                    copy_temporary,
                    table: table.clone(),
                    schema: schema.clone(),
                    // Table identity changes cannot alter descendants' column types.
                    recursive: (recursive && column.is_some()).then(|| pending.parents.clone()),
                    column,
                    rename: renamed_from.map(|source| crate::statement_facts::PendingRename {
                        source,
                        committed: Default::default(),
                    }),
                    path: (!self.state.unknown_path)
                        .then(|| self.state.search_path.clone().unwrap_or_default()),
                    presence: if !creates_table && schema.is_none() {
                        pending.presence.clone()
                    } else {
                        types::inventory(&pending.presence, copy, target)
                    },
                    action,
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
                                Other,
                            );
                        }
                        Op::AddColumn {
                            column_def,
                            if_not_exists,
                            ..
                        } => {
                            let action = if *if_not_exists { GuardedAdd } else { Other };
                            record(
                                &table.name,
                                None,
                                Some(ident_key(&column_def.name)),
                                boolean_type(&column_def.data_type),
                                None,
                                action,
                            );
                        }
                        Op::DropColumn { column_names, .. } => {
                            for column in column_names {
                                let key = Some(ident_key(column));
                                record(&table.name, None, key, None, None, Drop);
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
                                Other,
                            );
                        }
                        Op::RenameTable { table_name } => {
                            let owner = record(&table.name, None, None, None, None, RenameSource);
                            let (RenameTableNameKind::To(name) | RenameTableNameKind::As(name)) =
                                table_name;
                            let source = crate::idents::object_name_identity(&table.name);
                            record(name, owner, None, None, Some(source), Other);
                        }
                        // Defaults, nullability and constraints leave the argument type intact.
                        _ => {}
                    }
                }
            }
            Statement::CreateTable(table) => {
                if let Some(action) = copied_columns(table, tokens) {
                    record(&table.name, None, None, None, None, action);
                }
                for column in &table.columns {
                    record(
                        &table.name,
                        None,
                        Some(ident_key(&column.name)),
                        boolean_type(&column.data_type),
                        None,
                        Other,
                    );
                }
            }
            Statement::Drop {
                names,
                object_type: sqlparser::ast::ObjectType::Table,
                ..
            } => {
                for name in names {
                    record(name, None, None, None, None, Other);
                }
            }
            _ => {}
        }
        // Outside BEGIN a statement commits immediately. Keep its evidence for
        // checked-only files and let migration reads use the replayed catalog.
        if self.transaction.is_none() {
            let pending = &mut self.state.pending_ddl;
            pending.committed_len = pending.changes.len();
        }
        self.track_parents(statement);
    }
}
