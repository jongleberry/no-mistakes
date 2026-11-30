use super::{Context, SchemaCatalog};
use crate::codebase::postgres::collect_prepared_schema_facts;
use no_mistakes_postgres_sql::idents::{parse_relation_identity, relation_part_key};
use std::collections::BTreeMap;
use std::path::Path;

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
    for file in collect_prepared_schema_facts(
        context.root,
        context.files,
        &context.options.schema,
        context.facts,
    )? {
        let mut index_order = BTreeMap::<usize, (usize, usize)>::new();
        for index in file.indexes.iter().filter(|index| index.name.is_some()) {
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

pub(super) fn catalog_index_key(name: &str) -> String {
    name.starts_with('"')
        .then(|| parse_relation_identity(name))
        .flatten()
        .unwrap_or_else(|| relation_part_key(name))
}
