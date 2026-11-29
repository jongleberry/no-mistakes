use crate::dml::writes::{names, width};
use crate::idents::{ident_key, unwrap_expr};
use crate::{SqlWriteColumns, SqlWriteFact};
use sqlparser::ast::Spanned;
use sqlparser::ast::{
    Assignment, AssignmentTarget, Expr, MergeAction, MergeInsertKind, MergeUpdateKind,
    OnConflictAction, OnInsert, Statement,
};

mod query;

pub(super) fn collect(statement: &Statement, out: &mut Vec<SqlWriteFact>) {
    collect_statement(statement, out);
    query::walk(statement, out);
}

fn collect_statement(statement: &Statement, out: &mut Vec<SqlWriteFact>) {
    let line = statement.span().start.line.max(1) as usize;
    let column = statement.span().start.column.max(1) as usize;
    match statement {
        Statement::Insert(insert) => {
            let Some(table) = names::table_object_name(&insert.table) else {
                return;
            };
            let column_keys = (!insert.columns.is_empty())
                .then(|| insert.columns.iter().map(column_key).collect());
            let columns = if insert.columns.is_empty() {
                SqlWriteColumns::Positional(
                    insert.source.as_deref().and_then(width::query_value_width),
                )
            } else {
                SqlWriteColumns::Named(
                    insert
                        .columns
                        .iter()
                        .map(crate::schema::relation_name)
                        .collect(),
                )
            };
            out.push(SqlWriteFact {
                table: table.clone(),
                columns,
                line,
                column,
                column_keys,
                self_assignment_only: false,
            });
            if let Some(OnInsert::OnConflict(conflict)) = &insert.on {
                if let OnConflictAction::DoUpdate(update) = &conflict.action {
                    out.push(assignments(&table, &update.assignments, line, column));
                }
            }
        }
        Statement::Update(update) => {
            if let Some(table) = names::table_with_joins_name(&update.table) {
                let mut write = assignments(&table, &update.assignments, line, column);
                write.self_assignment_only = update.from.is_none()
                    && update.table.joins.is_empty()
                    && !update.assignments.is_empty()
                    && update.assignments.iter().all(is_self_assignment);
                out.push(write);
            }
        }
        Statement::Merge(merge) => {
            let Some(table) = names::table_factor_name(&merge.table) else {
                return;
            };
            for clause in &merge.clauses {
                match &clause.action {
                    MergeAction::Update(update) => match &update.kind {
                        MergeUpdateKind::Set(values) => {
                            out.push(assignments(&table, values, line, column))
                        }
                        MergeUpdateKind::Wildcard => out.push(SqlWriteFact {
                            table: table.clone(),
                            columns: SqlWriteColumns::All,
                            line,
                            column,
                            column_keys: None,
                            self_assignment_only: false,
                        }),
                    },
                    MergeAction::Insert(insert) => {
                        let column_keys = (!insert.columns.is_empty())
                            .then(|| insert.columns.iter().map(column_key).collect());
                        let columns = if !insert.columns.is_empty() {
                            SqlWriteColumns::Named(
                                insert
                                    .columns
                                    .iter()
                                    .map(crate::schema::relation_name)
                                    .collect(),
                            )
                        } else {
                            match &insert.kind {
                                MergeInsertKind::Wildcard => SqlWriteColumns::All,
                                MergeInsertKind::Row => {
                                    SqlWriteColumns::Positional(Some(usize::MAX))
                                }
                                MergeInsertKind::Values(values) => SqlWriteColumns::Positional(
                                    values.rows.iter().map(|row| row.len()).max(),
                                ),
                            }
                        };
                        out.push(SqlWriteFact {
                            table: table.clone(),
                            columns,
                            line,
                            column,
                            column_keys,
                            self_assignment_only: false,
                        });
                    }
                    MergeAction::Delete { .. } | MergeAction::DoNothing { .. } => {}
                }
            }
        }
        _ => {}
    }
}

fn assignments(table: &str, values: &[Assignment], line: usize, column: usize) -> SqlWriteFact {
    SqlWriteFact {
        table: table.into(),
        columns: SqlWriteColumns::Named(
            values
                .iter()
                .flat_map(|value| names::assignment_column_names(&value.target))
                .collect(),
        ),
        line,
        column,
        column_keys: Some(
            values
                .iter()
                .flat_map(|value| names::assignment_column_keys(&value.target))
                .collect(),
        ),
        self_assignment_only: false,
    }
}

fn is_self_assignment(assignment: &Assignment) -> bool {
    let AssignmentTarget::ColumnName(target) = &assignment.target else {
        return false;
    };
    let [part] = target.0.as_slice() else {
        return false;
    };
    matches!(
        (part.as_ident(), unwrap_expr(&assignment.value)),
        (Some(left), Expr::Identifier(right)) if ident_key(left) == ident_key(right)
    )
}

fn column_key(name: &sqlparser::ast::ObjectName) -> String {
    crate::idents::object_name_ident(name)
        .map(crate::idents::ident_key)
        .unwrap_or_default()
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
