use super::super::redundancy::{coverage, table_identity, Coverage, LiveIndex};
use super::super::{MigrationRunner, RunnerSession, RunnerTransaction};
use no_mistakes_postgres_sql::{
    idents::{relation_suffix_key, relation_suffix_name, truncate_identifier},
    schema_state::{SchemaIndex, SchemaState},
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::{collections::BTreeMap, path::Path};

pub(super) struct Projection {
    by_file: BTreeMap<String, BTreeMap<usize, Vec<Survivor>>>,
}

struct Survivor {
    schema: String,
    table: String,
    index: SchemaIndex,
}

pub(super) fn project(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    runner: MigrationRunner,
) -> Projection {
    let files: Vec<_> = facts
        .iter()
        .map(|file| (relative_slash_path(root, &file.path), *file))
        .collect();
    let refs: Vec<_> = files
        .iter()
        .map(|(file, facts)| (file.as_str(), *facts))
        .collect();
    let mut projection = Projection {
        by_file: BTreeMap::new(),
    };
    let state = SchemaState::for_index_comparison(
        &refs,
        runner.session == RunnerSession::Shared,
        runner.transaction == RunnerTransaction::PerFile,
    );
    for ((schema, table), relation) in state.relations {
        for index in relation.indexes.into_values() {
            if let Some(order) = index.provenance.index_origin {
                projection
                    .by_file
                    .entry(index.provenance.file.clone())
                    .or_default()
                    .entry(order)
                    .or_default()
                    .push(Survivor {
                        schema: schema.clone(),
                        table: table.clone(),
                        index,
                    });
            }
        }
    }
    projection
}

// The session determines which statement ran. The schema projection also
// knows about relation-name collisions and automatic partition attachment.
pub(super) fn compare<'a, 's>(
    index: &LiveIndex<'_>,
    other: &'a LiveIndex<'_>,
    resolve: &impl Fn(&LiveIndex<'_>) -> Option<Resolved<'s>>,
) -> Option<Coverage<'a>> {
    // Avoid replay for unrelated keys. A protected index can cover a copy
    // even when its name sorts after that copy.
    coverage(index.index, other.index, true)?;
    let short = resolve(index)?;
    if short.protected {
        return None;
    }
    if let (Some(a), Some(b)) = (&index.index.name, &other.index.name) {
        if truncate_identifier(relation_suffix_name(a))
            == truncate_identifier(relation_suffix_name(b))
        {
            return None;
        }
    }
    let long = resolve(other)?;
    if short.schema != long.schema || short.table != long.table {
        return None;
    }
    coverage(index.index, other.index, long.protected)
}

pub(super) struct Resolved<'a> {
    schema: &'a str,
    table: &'a str,
    protected: bool,
}

// SQL replay binds an unqualified statement to its active search path.
// The configured catalog schema cannot tell us where the index was created.
pub(super) fn resolve<'a>(
    projection: &'a Projection,
    candidate: &LiveIndex<'_>,
) -> Option<Resolved<'a>> {
    let table = table_identity(candidate.index);
    let schema = table
        .strip_suffix(relation_suffix_key(table))
        .and_then(|prefix| prefix.strip_suffix('.'))
        .map(relation_suffix_name);
    let name = relation_suffix_name(table);
    let creations = projection
        .by_file
        .get(&candidate.rel)?
        .get(&candidate.index.source_order)?;
    // A statement may declare several constraints or create partition copies.
    creations
        .iter()
        .filter(|item| item.table == name && schema.as_ref().is_none_or(|s| s == &item.schema))
        .find_map(|item| {
            Some(Resolved {
                schema: &item.schema,
                table: &item.table,
                protected: protected(candidate, &item.index)?,
            })
        })
}

fn protected(candidate: &LiveIndex<'_>, stored: &SchemaIndex) -> Option<bool> {
    let index = candidate.index;
    if !stored.proven
        || stored.unique != index.unique
        || stored.keys.len() != index.columns.len()
        || !stored
            .keys
            .iter()
            .zip(&index.columns)
            .all(|(a, b)| a.column == b.name)
    {
        return None;
    }
    let Some(name) = &index.name else {
        return (stored.constraint_backed && stored.unique).then_some(true);
    };
    if stored.name != relation_suffix_name(name) || stored.include_columns != index.include_columns
    {
        return None;
    }
    Some(stored.constraint_backed || stored.attached_partition()?)
}
