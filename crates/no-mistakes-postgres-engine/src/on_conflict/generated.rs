use super::{form_is_self, ConstraintReplays};
use crate::types::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::statement_facts::{
    SqlConflictArbiter, SqlInsertFact, SqlOnConflictAction, SqlOnConflictFact,
    SqlStatementFileFacts,
};
use std::path::Path;

fn declares_no_table(schema: &[SqlSchemaFileFacts]) -> bool {
    schema.iter().all(|file| file.tables.is_empty())
}

/// Whether `file` has an upsert whose generated arbiter goes unchecked because
/// `schema` declares no table.
pub fn unchecked_without_tables(
    file: &SqlStatementFileFacts,
    schema: &[SqlSchemaFileFacts],
) -> bool {
    declares_no_table(schema)
        && file
            .inserts
            .iter()
            .chain(&file.dynamic_execute_inserts)
            .filter(|insert| insert.executed && !insert.guarded_select)
            .filter_map(|insert| insert.on_conflict.as_ref())
            .any(|conflict| {
                conflict.action == SqlOnConflictAction::DoUpdate
                    && !matches!(conflict.arbiter, SqlConflictArbiter::Unknown)
            })
}

pub(super) fn judge(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
    replays: Option<&ConstraintReplays>,
) -> Option<String> {
    if matches!(conflict.arbiter, SqlConflictArbiter::Unknown) {
        return None;
    }
    if declares_no_table(schema) {
        return None;
    }
    let Some(table) = schema
        .iter()
        .flat_map(|file| file.tables.iter())
        .find(|table| table.table_name.eq_ignore_ascii_case(&insert.table))
    else {
        return Some(format!(
            "target table {} is missing from schema facts; generated-arbiter cannot be proven",
            insert.table
        ));
    };
    let arbiter_cols = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) | SqlConflictArbiter::Expressions { columns, .. } => {
            columns.clone()
        }
        SqlConflictArbiter::Constraint(name) => {
            if !table.columns.iter().any(|column| column.is_generated) {
                return None;
            }
            match super::constraint::columns(name, insert, insert_path, schema, None, replays) {
                Some(columns) => columns,
                None => {
                    return conflict
                        .assignments
                        .iter()
                        .any(|assignment| !form_is_self(&assignment.form, &assignment.column))
                        .then(|| super::constraint::unproven_constraint(name))
                }
            }
        }
        SqlConflictArbiter::Unknown => return None,
    };
    for column in table.columns.iter().filter(|column| column.is_generated) {
        if !arbiter_cols
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&column.name))
        {
            continue;
        }
        let sources = if column.generated_source_columns.is_empty() {
            &column.generated_function_arg_columns
        } else {
            &column.generated_source_columns
        };
        for assignment in &conflict.assignments {
            if sources
                .iter()
                .any(|source| source.eq_ignore_ascii_case(&assignment.column))
                && !form_is_self(&assignment.form, &assignment.column)
            {
                return Some(format!(
                    "ON CONFLICT DO UPDATE assigns a source column of generated arbiter {}",
                    column.name
                ));
            }
        }
    }
    None
}

pub(super) fn arbiter_source_columns(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
    replays: Option<&ConstraintReplays>,
) -> Result<Vec<String>, String> {
    let generated = schema
        .iter()
        .flat_map(|file| file.tables.iter())
        .filter(|table| table.table_name.eq_ignore_ascii_case(&insert.table))
        .flat_map(|table| table.columns.iter())
        .filter(|column| column.is_generated)
        .collect::<Vec<_>>();
    let (arbiter, mut sources) = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) | SqlConflictArbiter::Expressions { columns, .. } => {
            (columns.clone(), Vec::new())
        }
        SqlConflictArbiter::Constraint(name) => {
            match super::constraint::columns(name, insert, insert_path, schema, None, replays) {
                Some(columns) => (columns.clone(), columns),
                None if generated.is_empty() => return Ok(Vec::new()),
                None => return Err(format!("behind constraint {name}")),
            }
        }
        SqlConflictArbiter::Unknown => return Ok(Vec::new()),
    };
    for column in generated {
        if !arbiter
            .iter()
            .any(|name| name.eq_ignore_ascii_case(&column.name))
        {
            continue;
        }
        sources.extend(if column.generated_source_columns.is_empty() {
            column.generated_function_arg_columns.clone()
        } else {
            column.generated_source_columns.clone()
        });
    }
    Ok(sources)
}
