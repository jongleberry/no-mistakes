use super::{Context, SchemaCatalog};
use crate::codebase::postgres::{postgres_sql_paths, SqlVerdictStatus};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) struct Creator<'a> {
    pub path: &'a Path,
    pub line: usize,
    pub first_on_line: bool,
    pub last_on_line: bool,
}

type Sites<'a> = BTreeMap<(String, String), Vec<Creator<'a>>>;

pub(super) fn collect<'a>(
    context: &Context<'a>,
    catalog: &SchemaCatalog,
) -> anyhow::Result<Sites<'a>> {
    let mut creators = Sites::new();
    if context.options.schema.sql_include.is_empty() {
        return Ok(creators);
    }
    for path in postgres_sql_paths(context.root, context.files, &context.options.schema)? {
        let Some(file) = context.facts.postgres_readable_schema(&path)? else {
            read_source(context, &path);
            continue;
        };
        let file = file.ddl_facts();
        let mut index_order = BTreeMap::<usize, (usize, usize)>::new();
        for index in &file.indexes {
            let (first, last) = index_order
                .entry(index.line)
                .or_insert((index.source_order, index.source_order));
            *first = (*first).min(index.source_order);
            *last = (*last).max(index.source_order);
        }
        for index in &file.indexes {
            let table = index.table_identity.as_deref().unwrap_or(&index.table_name);
            let relation = catalog
                .relation(table)
                .map(|table| &table.name)
                .or_else(|| catalog.materialized_view(table).map(|view| &view.name));
            let Some((relation, name)) = relation.zip(index.name.as_ref()) else {
                continue;
            };
            let (first, last) = index_order[&index.line];
            creators
                .entry((relation.clone(), name.clone()))
                .or_default()
                .push(Creator {
                    path: &file.path,
                    line: index.line,
                    first_on_line: index.source_order == first,
                    last_on_line: index.source_order == last,
                });
        }
    }
    Ok(creators)
}

pub(super) fn read_source(context: &Context<'_>, path: &Path) -> Option<Arc<str>> {
    match context.sources.read_source_path(path) {
        Ok(source) => Some(source),
        Err(_) => {
            context.report(
                super::sql_rel(context.root, path),
                1,
                "",
                SqlVerdictStatus::Abstain,
                "Cannot analyze the narrower partial-index creator: could not read the SQL file. Restore read access to the migration.".into(),
            );
            None
        }
    }
}
