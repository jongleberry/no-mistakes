use super::catalog_schema::{resolve_target, ResolvedGeneratedColumn, TargetSchema};
use super::form_is_self;
use crate::catalog::SchemaCatalog;
use crate::types::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::statement_facts::{
    SqlConflictArbiter, SqlInsertFact, SqlOnConflictFact,
};

pub(super) fn judge(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    schema: &[SqlSchemaFileFacts],
    schema_catalog: Option<&SchemaCatalog>,
) -> Option<String> {
    let arbiter_cols = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) | SqlConflictArbiter::Expressions { columns, .. } => {
            columns.as_slice()
        }
        _ => return None,
    };
    let columns = match resolve_target(insert, schema, schema_catalog) {
        TargetSchema::NoSchemaScope => return None,
        TargetSchema::MissingTable(table) => {
            return Some(format!(
            "target table {table} is missing from schema facts; generated-arbiter cannot be proven"
        ))
        }
        TargetSchema::Resolved {
            generated_columns, ..
        } => generated_columns,
    };
    let has_non_self_assignment = conflict
        .assignments
        .iter()
        .any(|assignment| !form_is_self(&assignment.form, &assignment.column));
    for column in columns {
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
    None
}

pub(super) fn arbiter_source_columns(
    insert: &SqlInsertFact,
    conflict: &SqlOnConflictFact,
    schema: &[SqlSchemaFileFacts],
    schema_catalog: Option<&SchemaCatalog>,
) -> Result<Vec<String>, String> {
    let arbiter = match &conflict.arbiter {
        SqlConflictArbiter::Columns(columns) | SqlConflictArbiter::Expressions { columns, .. } => {
            columns.as_slice()
        }
        _ => return Ok(Vec::new()),
    };
    let TargetSchema::Resolved {
        generated_columns, ..
    } = resolve_target(insert, schema, schema_catalog)
    else {
        return Ok(Vec::new());
    };
    let mut sources = Vec::new();
    for ResolvedGeneratedColumn {
        name,
        exact_case,
        sources: column_sources,
    } in generated_columns
    {
        if !arbiter
            .iter()
            .any(|candidate| column_matches(candidate, &name, exact_case))
        {
            continue;
        }
        match column_sources {
            Ok(cols) => sources.extend(cols),
            Err(()) => return Err(name),
        }
    }
    Ok(sources)
}

fn column_matches(left: &str, right: &str, exact_case: bool) -> bool {
    if exact_case {
        left == right
    } else {
        left.eq_ignore_ascii_case(right)
    }
}
