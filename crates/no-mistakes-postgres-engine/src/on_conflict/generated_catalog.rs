use super::catalog_schema::{
    column_matches, resolve_target, ResolvedGeneratedColumn, TargetSchema,
};
use super::constraint::unproven_constraint;
use super::{form_is_self, ConstraintReplays};
use crate::catalog::SchemaCatalog;
use crate::types::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::statement_facts::{
    SqlConflictArbiter, SqlInsertFact, SqlOnConflictFact,
};
use std::path::Path;

pub(super) fn judge(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
    catalog: &SchemaCatalog,
    replays: Option<&ConstraintReplays>,
) -> Option<String> {
    if matches!(conflict.arbiter, SqlConflictArbiter::Unknown) {
        return None;
    }
    let (generated_columns, non_generated_columns, columns_complete) =
        match resolve_target(insert, insert_path, schema, catalog) {
            TargetSchema::MissingTable(table) => {
                return Some(format!(
            "target table {table} is missing from schema facts; generated-arbiter cannot be proven"
        ))
            }
            TargetSchema::Resolved {
                generated_columns,
                non_generated_columns,
                columns_complete,
                ..
            } => (generated_columns, non_generated_columns, columns_complete),
        };
    let has_non_self_assignment = conflict
        .assignments
        .iter()
        .any(|assignment| !form_is_self(&assignment.form, &assignment.column));
    let constraint_cols;
    let arbiter_cols = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) | SqlConflictArbiter::Expressions { columns, .. } => {
            columns.as_slice()
        }
        SqlConflictArbiter::Constraint(name) => {
            constraint_cols = super::constraint::columns(
                name,
                insert,
                insert_path,
                schema,
                Some(catalog),
                replays,
            );
            match &constraint_cols {
                Some(columns) => columns.as_slice(),
                None => {
                    return (has_non_self_assignment
                        && (!generated_columns.is_empty() || !columns_complete))
                        .then(|| unproven_constraint(name))
                }
            }
        }
        SqlConflictArbiter::Unknown => return None,
    };
    for column in &generated_columns {
        if !arbiter_cols
            .iter()
            .any(|name| column_matches(name, &column.name, column.exact_case))
        {
            continue;
        }
        let Ok(sources) = &column.sources else {
            if has_non_self_assignment {
                return Some(format!(
                    "cannot prove source columns of generated arbiter {}",
                    column.name
                ));
            }
            continue;
        };
        for assignment in &conflict.assignments {
            if sources
                .iter()
                .any(|source| column_matches(source, &assignment.column, column.exact_case))
                && !form_is_self(&assignment.form, &assignment.column)
            {
                return Some(format!(
                    "ON CONFLICT DO UPDATE assigns a source column of generated arbiter {}",
                    column.name
                ));
            }
        }
    }
    if !columns_complete && has_non_self_assignment {
        if let Some(unproven) =
            first_unproven_arbiter(arbiter_cols, &generated_columns, &non_generated_columns)
        {
            return Some(format!(
                "cannot prove source columns of generated arbiter {unproven}"
            ));
        }
    }
    None
}

pub(super) fn arbiter_source_columns(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
    catalog: &SchemaCatalog,
    replays: Option<&ConstraintReplays>,
) -> Result<Vec<String>, String> {
    if matches!(conflict.arbiter, SqlConflictArbiter::Unknown) {
        return Ok(Vec::new());
    }
    let TargetSchema::Resolved {
        generated_columns,
        non_generated_columns,
        columns_complete,
        ..
    } = resolve_target(insert, insert_path, schema, catalog)
    else {
        return Ok(Vec::new());
    };
    let constraint_cols;
    let arbiter = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) | SqlConflictArbiter::Expressions { columns, .. } => {
            columns.as_slice()
        }
        SqlConflictArbiter::Constraint(name) => {
            constraint_cols = super::constraint::columns(
                name,
                insert,
                insert_path,
                schema,
                Some(catalog),
                replays,
            );
            match &constraint_cols {
                Some(columns) => columns.as_slice(),
                None if generated_columns.is_empty() && columns_complete => return Ok(Vec::new()),
                None => return Err(format!("behind constraint {name}")),
            }
        }
        SqlConflictArbiter::Unknown => return Ok(Vec::new()),
    };
    let mut sources = Vec::new();
    for ResolvedGeneratedColumn {
        name,
        exact_case,
        sources: column_sources,
    } in &generated_columns
    {
        if !arbiter
            .iter()
            .any(|candidate| column_matches(candidate, name, *exact_case))
        {
            continue;
        }
        match column_sources {
            Ok(cols) => sources.extend(cols.iter().cloned()),
            Err(()) => return Err(name.clone()),
        }
    }
    if !columns_complete {
        if let Some(unproven) =
            first_unproven_arbiter(arbiter, &generated_columns, &non_generated_columns)
        {
            return Err(unproven.to_string());
        }
    }
    if let SqlConflictArbiter::Constraint(_) = conflict.arbiter {
        sources.extend(arbiter.iter().cloned());
    }
    Ok(sources)
}

fn first_unproven_arbiter<'a>(
    arbiter_cols: &'a [String],
    generated: &[ResolvedGeneratedColumn],
    non_generated: &[(String, bool)],
) -> Option<&'a str> {
    arbiter_cols
        .iter()
        .find(|candidate| {
            !generated
                .iter()
                .any(|col| column_matches(candidate, &col.name, col.exact_case))
                && !non_generated
                    .iter()
                    .any(|(name, exact)| column_matches(candidate, name, *exact))
        })
        .map(String::as_str)
}
