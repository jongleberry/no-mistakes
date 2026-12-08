use super::RULE_ID;
use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_sql::idents::catalog_name_key;
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, RuleSources};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub enum SchemaInput<'a> {
    Facts(&'a SqlSchemaFileFacts),
    Unreadable(&'a Path),
}

#[derive(Clone, Copy)]
pub(super) struct Creator<'a> {
    pub path: &'a Path,
    pub line: usize,
    pub first_on_line: bool,
    pub last_on_line: bool,
}

pub(super) type Sites<'a> = BTreeMap<(String, String), Vec<Creator<'a>>>;

pub(super) fn collect<'a>(
    root: &Path,
    schema_inputs: &[SchemaInput<'a>],
    catalog: &SchemaCatalog,
    sources: &impl RuleSources,
    failures: &mut Vec<RuleFinding>,
) -> Sites<'a> {
    let mut creators = Sites::new();
    for input in schema_inputs {
        let file = match input {
            SchemaInput::Facts(file) => file.ddl_facts(),
            SchemaInput::Unreadable(path) => {
                let _ = read_source(root, sources, path, failures);
                continue;
            }
        };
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
    creators
}

pub(super) fn unique<'a>(sites: &Sites<'a>, relation: &str, stored: &str) -> Option<Creator<'a>> {
    let name = catalog_name_key(stored);
    match sites.get(&(relation.to_owned(), name))?.as_slice() {
        [creator] => Some(*creator),
        _ => None,
    }
}

pub(super) fn read_source(
    root: &Path,
    sources: &impl RuleSources,
    path: &Path,
    failures: &mut Vec<RuleFinding>,
) -> Option<Arc<str>> {
    match sources.read_source_path(path) {
        Ok(source) => Some(source),
        Err(error) => {
            failures.push(read_failure(root, path, RULE_ID, &error));
            None
        }
    }
}
