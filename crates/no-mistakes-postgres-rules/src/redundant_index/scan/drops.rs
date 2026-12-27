use super::super::redundancy::{table_identity, LiveIndex};
use no_mistakes_postgres_sql::idents::{relation_part_key, relation_suffix_key};
use no_mistakes_postgres_sql::migration_order::cmp_sql_rel;
use no_mistakes_postgres_sql::{SqlCreateIndexMetadata, SqlDropIndexMetadata, SqlSchemaFileFacts};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::path::Path;

pub(super) struct LiveDrop {
    file: String,
    name: String,
    line: usize,
    source_order: usize,
}

pub(super) fn live_indexes<'a, 's>(
    root: &Path,
    schema: &[&'a SqlSchemaFileFacts],
    index_drops: &[LiveDrop],
    table_drops: &[LiveDrop],
    default_schema: &str,
    resolve: &impl Fn(&LiveIndex<'_>) -> Option<super::equal::Resolved<'s>>,
) -> BTreeMap<String, Vec<(LiveIndex<'a>, bool)>> {
    use no_mistakes_postgres_sql::types::{
        SqlMigrationDefinitionEvent as Event, SqlMigrationIndexEffect as Effect,
    };
    // Preserve lazy replay for migrations with no table renames.
    let renamed = schema.iter().any(|file| {
        file.definition_events.iter().any(|event| {
            matches!(
                event,
                Event::AlterIndexOwner {
                    effect: Effect::RenameTable(_),
                    ..
                }
            )
        })
    });
    let mut indexes = BTreeMap::<String, Vec<(LiveIndex<'a>, bool)>>::new();
    for &file in schema {
        let rel = relative_slash_path(root, &file.path);
        for index in &file.indexes {
            let dropped = dropped_later(index_drops, &rel, index, |drop| {
                drops_index(drop, index, default_schema)
            }) || dropped_later(table_drops, &rel, index, |drop| {
                qualified(drop, default_schema) == qualified(table_identity(index), default_schema)
            });
            // The legacy prefix check uses conservative name matching.
            // Equal-key comparisons instead verify schema-resolved drops.
            let live = LiveIndex {
                rel: rel.clone(),
                path: &file.path,
                index,
            };
            let group = renamed
                .then(|| resolve(&live))
                .flatten()
                .and_then(|resolved| resolved.relation)
                .map(|(_, table)| relation_part_key(table))
                .unwrap_or_else(|| relation_suffix_key(table_identity(index)).to_string());
            indexes.entry(group).or_default().push((live, dropped));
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
    file: &str,
    index: &SqlCreateIndexMetadata,
    names: impl Fn(&str) -> bool,
) -> bool {
    drops
        .iter()
        .any(|drop| names(&drop.name) && is_later(drop, file, index.line, index.source_order))
}

/// `CREATE INDEX` cannot name a schema: the index is in the schema of its table.
/// A drop without a schema matches by name alone, because `search_path` can make
/// it mean an index in any schema.
fn drops_index(drop: &str, index: &SqlCreateIndexMetadata, default_schema: &str) -> bool {
    let Some(name) = index.name.as_deref() else {
        return false;
    };
    let Some(schema) = schema_key(drop) else {
        return drop == name;
    };
    relation_suffix_key(drop) == name
        && schema == schema_key(table_identity(index)).unwrap_or(&relation_part_key(default_schema))
}

fn schema_key(identity: &str) -> Option<&str> {
    let prefix = identity
        .strip_suffix(relation_suffix_key(identity))?
        .strip_suffix('.')?;
    Some(relation_suffix_key(prefix))
}

fn qualified<'a>(table: &'a str, default_schema: &str) -> Cow<'a, str> {
    if schema_key(table).is_some() {
        Cow::Borrowed(table)
    } else {
        Cow::Owned(format!("{}.{table}", relation_part_key(default_schema)))
    }
}

fn is_later(drop: &LiveDrop, index_file: &str, index_line: usize, source_order: usize) -> bool {
    match cmp_sql_rel(&drop.file, index_file) {
        Ordering::Greater => true,
        Ordering::Equal => (drop.line, drop.source_order) > (index_line, source_order),
        Ordering::Less => false,
    }
}
