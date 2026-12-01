use super::{Context, SchemaCatalog};
use crate::codebase::postgres::postgres_sql_paths;
use no_mistakes_rule_kernel::finding::RuleFinding;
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
    failures: &mut Vec<RuleFinding>,
) -> anyhow::Result<Sites<'a>> {
    let mut creators = Sites::new();
    if context.options.schema.sql_include.is_empty() {
        return Ok(creators);
    }
    for path in postgres_sql_paths(context.root, context.files, &context.options.schema)? {
        let Some(file) = context.facts.postgres_readable_schema(&path)? else {
            let _ = read_source(context, &path, failures);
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

pub(super) fn unique<'a>(sites: &Sites<'a>, relation: &str, stored: &str) -> Option<Creator<'a>> {
    let name = no_mistakes_postgres_sql::idents::catalog_name_key(stored);
    match sites.get(&(relation.to_owned(), name))?.as_slice() {
        [creator] => Some(*creator),
        _ => None,
    }
}

pub(super) fn read_source(
    context: &Context<'_>,
    path: &Path,
    failures: &mut Vec<RuleFinding>,
) -> Option<Arc<str>> {
    match context.sources.read_source_path(path) {
        Ok(source) => Some(source),
        Err(error) => {
            failures.push(crate::codebase::rules::source_access::read_failure(
                context.root,
                path,
                super::RULE_ID,
                &error,
            ));
            None
        }
    }
}
