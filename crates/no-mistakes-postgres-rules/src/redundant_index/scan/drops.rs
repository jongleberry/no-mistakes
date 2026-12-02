use super::super::redundancy::LiveIndex;
use no_mistakes_postgres_sql::migration_order::cmp_sql_rel;
use no_mistakes_postgres_sql::{SqlDropIndexMetadata, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;

pub(super) struct LiveDrop {
    file: String,
    name: String,
    line: usize,
    source_order: usize,
}

pub(super) fn live_indexes<'a>(
    root: &Path,
    schema: &[&'a SqlSchemaFileFacts],
    index_drops: &[LiveDrop],
    table_drops: &[LiveDrop],
) -> BTreeMap<String, Vec<LiveIndex<'a>>> {
    let mut indexes = BTreeMap::<String, Vec<LiveIndex<'a>>>::new();
    for &file in schema {
        let rel = relative_slash_path(root, &file.path);
        for index in &file.indexes {
            if dropped_later(
                index_drops,
                index.name.as_deref(),
                &rel,
                index.line,
                index.source_order,
            ) || dropped_later(
                table_drops,
                Some(index.table_name.as_str()),
                &rel,
                index.line,
                index.source_order,
            ) {
                continue;
            }
            indexes
                .entry(index.table_name.clone())
                .or_default()
                .push(LiveIndex {
                    rel: rel.clone(),
                    path: &file.path,
                    index,
                });
        }
    }
    indexes
}

pub(super) fn named_drops(
    root: &Path,
    schema: &[&SqlSchemaFileFacts],
    names: impl Fn(&SqlSchemaFileFacts) -> &[SqlDropIndexMetadata],
) -> Vec<LiveDrop> {
    schema
        .iter()
        .flat_map(|file| {
            let rel = relative_slash_path(root, &file.path);
            names(file).iter().map(move |drop| LiveDrop {
                file: rel.clone(),
                name: drop.name.clone(),
                line: drop.line,
                source_order: drop.source_order,
            })
        })
        .collect()
}

fn dropped_later(
    drops: &[LiveDrop],
    name: Option<&str>,
    file: &str,
    line: usize,
    source_order: usize,
) -> bool {
    let Some(name) = name else {
        return false;
    };
    drops
        .iter()
        .any(|drop| drop.name == name && is_later(drop, file, line, source_order))
}

fn is_later(drop: &LiveDrop, index_file: &str, index_line: usize, source_order: usize) -> bool {
    match cmp_sql_rel(&drop.file, index_file) {
        Ordering::Greater => true,
        Ordering::Equal => (drop.line, drop.source_order) > (index_line, source_order),
        Ordering::Less => false,
    }
}
