use super::catalog_schema::{parse_generated_sources, ResolvedGeneratedColumn, TargetSchema};
use crate::catalog::SchemaCatalog;
use crate::types::{SqlColumnMetadata, SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_postgres_sql::idents::{parse_relation_identity, relation_suffix_key};
use no_mistakes_postgres_sql::statement_facts::SqlInsertFact;

pub(super) fn resolve_inline_table(
    effective: &str,
    insert: &SqlInsertFact,
    schema: &[SqlSchemaFileFacts],
    catalog: Option<&SchemaCatalog>,
) -> Option<TargetSchema> {
    let target_key = parse_relation_identity(effective)?;
    let declared_schema = catalog.and_then(SchemaCatalog::declared_schema);
    let strict = catalog.is_some();
    let mut found: Option<(bool, Vec<SqlColumnMetadata>)> = None;
    for event in schema
        .iter()
        .filter(|file| file.table_events_collected)
        .flat_map(|file| &file.table_events)
    {
        match event {
            SqlTableSchemaEvent::Create {
                relation_key,
                columns_complete,
                columns,
                ..
            } if inline_key_matches(relation_key, &target_key, declared_schema, strict) => {
                found = Some((*columns_complete, columns.clone()));
            }
            SqlTableSchemaEvent::AddColumn {
                relation_key,
                column,
                ..
            } if inline_key_matches(relation_key, &target_key, declared_schema, strict) => {
                if let Some((_, cols)) = found.as_mut() {
                    cols.push(column.clone());
                }
            }
            SqlTableSchemaEvent::DropColumn {
                relation_key,
                columns,
                ..
            } if inline_key_matches(relation_key, &target_key, declared_schema, strict) => {
                if let Some((_, cols)) = found.as_mut() {
                    cols.retain(|existing| !columns.contains(&existing.name));
                }
            }
            SqlTableSchemaEvent::Drop { relation_key, .. }
                if inline_key_matches(relation_key, &target_key, declared_schema, strict) =>
            {
                found = None;
            }
            _ => {}
        }
    }
    if let Some((complete, columns)) = found {
        if !complete {
            return Some(TargetSchema::MissingTable(effective.to_string()));
        }
        return Some(TargetSchema::Resolved {
            generated_columns: inline_generated(&columns, true),
            missing_partition_ancestor: None,
        });
    }
    let legacy = schema
        .iter()
        .filter(|file| !file.table_events_collected)
        .flat_map(|file| &file.tables)
        .find(|table| table.table_name.eq_ignore_ascii_case(&insert.table))?;
    Some(TargetSchema::Resolved {
        generated_columns: inline_generated(&legacy.columns, false),
        missing_partition_ancestor: None,
    })
}

fn inline_key_matches(
    event_key: &str,
    target_key: &str,
    declared_schema: Option<&str>,
    strict_schema: bool,
) -> bool {
    if event_key == target_key {
        return true;
    }
    let event_suffix = relation_suffix_key(event_key);
    let target_suffix = relation_suffix_key(target_key);
    if event_suffix != target_suffix {
        return false;
    }
    if !strict_schema {
        return true;
    }
    let Some(own) = declared_schema else {
        return false;
    };
    let own_qualified = format!("{own}.{event_suffix}");
    (event_key == event_suffix && target_key == own_qualified)
        || (target_key == target_suffix && event_key == own_qualified)
}

fn inline_generated(
    columns: &[SqlColumnMetadata],
    exact_case: bool,
) -> Vec<ResolvedGeneratedColumn> {
    columns
        .iter()
        .filter(|column| column.is_generated)
        .map(|column| {
            let sources = if let Some(expr) = column.generated_expression.as_deref() {
                parse_generated_sources(Some(expr))
            } else if !column.generated_source_columns.is_empty() {
                Ok(column.generated_source_columns.clone())
            } else if !column.generated_function_arg_columns.is_empty() {
                Ok(column.generated_function_arg_columns.clone())
            } else {
                Err(())
            };
            ResolvedGeneratedColumn {
                name: column.name.clone(),
                exact_case,
                sources,
            }
        })
        .collect()
}
