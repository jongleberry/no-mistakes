use super::catalog_schema::{parse_generated_sources, ResolvedGeneratedColumn, TargetSchema};
use super::schema_script::{is_temporary_create, migration_order};
use crate::catalog::SchemaCatalog;
use crate::types::{SqlColumnMetadata, SqlSchemaFileFacts, SqlTableSchemaEvent};
use no_mistakes_invocation::RepoPath;
use no_mistakes_postgres_sql::idents::{parse_relation_identity, relation_suffix_key};
use no_mistakes_postgres_sql::migration_order::sort_sql_files;
use no_mistakes_postgres_sql::statement_facts::SqlInsertFact;
use std::path::Path;

pub(super) fn resolve_inline_table(
    effective: &str,
    insert: &SqlInsertFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
    catalog: &SchemaCatalog,
    shadowed: bool,
) -> Option<TargetSchema> {
    let target_key = parse_relation_identity(effective)?;
    let declared_schema = catalog.declared_schema();
    let embedded = matches!(
        insert_path.extension().and_then(|ext| ext.to_str()),
        Some("js" | "ts" | "mjs" | "mts" | "cjs" | "cts" | "tsx" | "jsx" | "rs")
    );
    // Path order is migration order. A replayed migration is judged without the
    // replay, so an insert that sees one is a query and may follow any file.
    let ordered = !embedded && !catalog.from_migrations();
    let mut collected: Vec<&SqlSchemaFileFacts> = schema
        .iter()
        .filter(|file| file.table_events_collected)
        // A temporary table hides every other file's table of that name.
        .filter(|file| !shadowed || file.path.as_path() == insert_path)
        .collect();
    sort_sql_files(&mut collected, |file| {
        RepoPath::slash_os_display(&file.path)
    });
    let mut found: Option<(bool, Vec<SqlColumnMetadata>)> = None;
    for file in collected {
        let own = file.path.as_path() == insert_path;
        if ordered && migration_order(&file.path, insert_path).is_gt() {
            continue;
        }
        let limit = (!embedded && own).then_some((insert.line, insert.column));
        for event in events_before(file, limit) {
            // Read in any order, another file's temporary table must not replace a
            // declaration. The fallback below still finds it, as `main` does.
            if !own && catalog.from_migrations() && is_temporary_create(event) {
                continue;
            }
            apply_event(event, &target_key, declared_schema, &mut found);
        }
    }
    if let Some((columns_complete, columns)) = found {
        return Some(TargetSchema::Resolved {
            generated_columns: inline_generated(&columns, true),
            non_generated_columns: inline_non_generated(&columns, true),
            columns_complete,
            columns_gap: String::new(),
            missing_partition_ancestor: None,
        });
    }
    let legacy = schema
        .iter()
        .filter(|file| catalog.from_migrations() || !file.table_events_collected)
        .flat_map(|file| &file.tables)
        .find(|table| table.table_name.eq_ignore_ascii_case(&insert.table))?;
    Some(TargetSchema::Resolved {
        generated_columns: inline_generated(&legacy.columns, false),
        non_generated_columns: inline_non_generated(&legacy.columns, false),
        columns_complete: true,
        columns_gap: String::new(),
        missing_partition_ancestor: None,
    })
}

fn events_before(
    file: &SqlSchemaFileFacts,
    limit: Option<(usize, usize)>,
) -> Vec<&SqlTableSchemaEvent> {
    let mut out: Vec<_> = file
        .table_events
        .iter()
        .filter(|event| limit.is_none_or(|(line, col)| event.precedes_write(line, col)))
        .collect();
    if let Some((line, col)) = limit {
        out.extend(
            file.rolled_back_table_events
                .iter()
                .filter(|(ev, rb)| ev.precedes_write(line, col) && (line, col) < *rb)
                .map(|(ev, _)| ev),
        );
        out.sort_by(|left, right| left.source_order().cmp(right.source_order()));
    }
    out
}

fn apply_event(
    event: &SqlTableSchemaEvent,
    target_key: &str,
    declared_schema: Option<&str>,
    found: &mut Option<(bool, Vec<SqlColumnMetadata>)>,
) {
    match event {
        SqlTableSchemaEvent::Create {
            relation_key,
            if_not_exists,
            columns_complete,
            columns,
            ..
        } if inline_key_matches(relation_key, target_key, declared_schema) => {
            if !(*if_not_exists && found.is_some()) {
                *found = Some((*columns_complete, columns.clone()));
            }
        }
        SqlTableSchemaEvent::AddColumn {
            relation_key,
            if_not_exists,
            column,
            ..
        } if inline_key_matches(relation_key, target_key, declared_schema) => {
            if let Some((_, cols)) = found.as_mut() {
                if !(*if_not_exists && cols.iter().any(|existing| existing.name == column.name)) {
                    cols.retain(|existing| existing.name != column.name);
                    cols.push(column.clone());
                }
            }
        }
        SqlTableSchemaEvent::DropColumn {
            relation_key,
            columns,
            ..
        } if inline_key_matches(relation_key, target_key, declared_schema) => {
            if let Some((_, cols)) = found.as_mut() {
                cols.retain(|existing| !columns.contains(&existing.name));
            }
        }
        SqlTableSchemaEvent::Drop { relation_key, .. }
            if inline_key_matches(relation_key, target_key, declared_schema) =>
        {
            *found = None;
        }
        _ => {}
    }
}

fn inline_key_matches(event_key: &str, target_key: &str, declared_schema: Option<&str>) -> bool {
    if event_key == target_key {
        return true;
    }
    let event_suffix = relation_suffix_key(event_key);
    let target_suffix = relation_suffix_key(target_key);
    if event_suffix != target_suffix {
        return false;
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

fn inline_non_generated(columns: &[SqlColumnMetadata], exact_case: bool) -> Vec<(String, bool)> {
    columns
        .iter()
        .filter(|column| !column.is_generated)
        .map(|column| (column.name.clone(), exact_case))
        .collect()
}
