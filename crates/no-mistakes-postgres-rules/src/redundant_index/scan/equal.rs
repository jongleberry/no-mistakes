use super::super::redundancy::{coverage, table_identity, Coverage, LiveIndex};
use no_mistakes_postgres_sql::{
    idents::{relation_suffix_key, relation_suffix_name, truncate_identifier},
    schema_state::{SchemaIndex, SchemaRelation, SchemaState},
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(super) struct Projection {
    relations: BTreeMap<String, Vec<SchemaRelation>>,
    // A column constraint is replayed at its own line. Index metadata
    // identifies the containing statement by file and source order.
    constraint_lines: BTreeSet<(String, usize, usize)>,
}

pub(super) fn project(root: &Path, facts: &[&SqlSchemaFileFacts]) -> Projection {
    let files: Vec<_> = facts
        .iter()
        .map(|file| (relative_slash_path(root, &file.path), *file))
        .collect();
    let refs: Vec<_> = files
        .iter()
        .map(|(file, facts)| (file.as_str(), *facts))
        .collect();
    let mut constraint_lines = BTreeSet::new();
    for (file, facts) in &files {
        for event in &facts.schema_events {
            if let [order] = event.source_order.as_slice() {
                for line in event.constraint_lines() {
                    constraint_lines.insert((file.clone(), *order, line));
                }
            }
        }
    }
    let mut relations = BTreeMap::<String, Vec<SchemaRelation>>::new();
    for ((_, name), relation) in SchemaState::from_named_files(&refs).relations {
        relations.entry(name).or_default().push(relation);
    }
    Projection {
        relations,
        constraint_lines,
    }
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
    if short.schema != long.schema {
        return None;
    }
    coverage(index.index, other.index, long.protected)
}

pub(super) struct Resolved<'a> {
    schema: &'a str,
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
    let relations = projection.relations.get(&relation_suffix_name(table))?;
    let mut matches = relations
        .iter()
        .filter(|relation| schema.as_ref().is_none_or(|name| name == &relation.schema))
        .filter_map(|relation| {
            Some(Resolved {
                schema: &relation.schema,
                protected: protected(projection, candidate, relation)?,
            })
        });
    let resolved = matches.next()?;
    // Same-line declarations in multiple schemas can look identical.
    matches.next().is_none().then_some(resolved)
}

fn protected(
    projection: &Projection,
    candidate: &LiveIndex<'_>,
    relation: &SchemaRelation,
) -> Option<bool> {
    let index = candidate.index;
    let survives = |stored: &SchemaIndex| {
        stored.proven
            && stored.provenance.file == candidate.rel
            && (stored.provenance.line == index.line
                || (index.name.is_none()
                    && projection.constraint_lines.contains(&(
                        candidate.rel.clone(),
                        index.source_order,
                        stored.provenance.line,
                    ))))
            && stored.unique == index.unique
            && stored.keys.len() == index.columns.len()
            && stored
                .keys
                .iter()
                .zip(&index.columns)
                .all(|(a, b)| a.column == b.name)
    };
    if let Some(name) = &index.name {
        let projected = relation.indexes.get(&relation_suffix_name(name))?;
        if !survives(projected) || projected.include_columns != index.include_columns {
            return None;
        }
        return Some(projected.constraint_backed || projected.attached_partition()?);
    }
    relation
        .indexes
        .values()
        .any(|stored| stored.constraint_backed && stored.unique && survives(stored))
        .then_some(true)
}
