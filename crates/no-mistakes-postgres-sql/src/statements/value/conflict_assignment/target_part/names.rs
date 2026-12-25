//! Which names in a subscript read the row an `INSERT` writes to.
use crate::idents::ident_key;
use crate::statement_facts::SqlSubscriptRead;
use sqlparser::ast::{Ident, Insert, ObjectNamePart, TableObject};

/// The names PostgreSQL accepts for the target row in `DO UPDATE`.
pub(in crate::statements) struct TargetNames {
    alias: Option<String>,
    schema: Option<String>,
    table: Option<String>,
    /// PL/pgSQL variables win over columns, so any name may be one.
    variables_win: bool,
}

impl TargetNames {
    pub(in crate::statements) fn of(insert: &Insert, variables_win: bool) -> Self {
        let mut parts = match &insert.table {
            TableObject::TableName(name) => name.0.iter().rev(),
            _ => [].iter().rev(),
        }
        .map(|part| ObjectNamePart::as_ident(part).map(ident_key));
        Self {
            alias: insert
                .table_alias
                .as_ref()
                .map(|alias| ident_key(&alias.alias)),
            table: parts.next().flatten(),
            schema: parts.next().flatten(),
            variables_win,
        }
    }

    /// Records what a column name reads. `parts` is the name as written.
    pub(super) fn read(&self, parts: &[&Ident], found: &mut Vec<SqlSubscriptRead>) {
        let keys: Vec<_> = parts.iter().map(|part| ident_key(part)).collect();
        let Some((column, qualifier)) = keys.split_last() else {
            return;
        };
        let target = match qualifier {
            // Only a variable or record named `excluded` could change what this reads.
            [name] if name == "excluded" => return,
            _ if self.variables_win => false,
            [name] => self.alias.as_ref().or(self.table.as_ref()) == Some(name),
            // An alias replaces the table name, with or without a schema.
            [schema, table] => {
                self.alias.is_none()
                    && self.schema.as_ref() == Some(schema)
                    && self.table.as_ref() == Some(table)
            }
            // A bare name is ambiguous with `EXCLUDED` unless it is a variable.
            _ => false,
        };
        found.push(if target {
            SqlSubscriptRead::Target {
                column: column.clone(),
                assigned: false,
            }
        } else {
            let written: Vec<_> = parts.iter().map(ToString::to_string).collect();
            SqlSubscriptRead::Unproven {
                text: Some(written.join(".")),
            }
        });
    }
}
