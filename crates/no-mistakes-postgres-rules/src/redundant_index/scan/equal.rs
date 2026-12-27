use super::super::redundancy::{coverage, table_identity, Coverage, LiveIndex};
use no_mistakes_postgres_sql::{
    idents::{relation_suffix_key, relation_suffix_name, truncate_identifier},
    schema_state::{SchemaIndex, SchemaState},
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::path::Path;

pub(super) fn project(root: &Path, facts: &[&SqlSchemaFileFacts]) -> SchemaState {
    let files: Vec<_> = facts
        .iter()
        .map(|file| (relative_slash_path(root, &file.path), *file))
        .collect();
    let refs: Vec<_> = files
        .iter()
        .map(|(file, facts)| (file.as_str(), *facts))
        .collect();
    SchemaState::from_named_files(&refs)
}

// The session determines which statement ran. The schema projection also
// knows about relation-name collisions and automatic partition attachment.
pub(super) fn compare<'a>(
    index: &LiveIndex<'_>,
    other: &'a LiveIndex<'_>,
    protected: &impl Fn(&LiveIndex<'_>) -> Option<bool>,
) -> Option<Coverage<'a>> {
    // Avoid replay for unrelated keys. A protected index can cover a copy
    // even when its name sorts after that copy.
    coverage(index.index, other.index, true)?;
    if protected(index)? {
        return None;
    }
    if let (Some(a), Some(b)) = (&index.index.name, &other.index.name) {
        if truncate_identifier(relation_suffix_name(a))
            == truncate_identifier(relation_suffix_name(b))
        {
            return None;
        }
    }
    coverage(index.index, other.index, protected(other)?)
}

pub(super) fn protected(
    state: &SchemaState,
    candidate: &LiveIndex<'_>,
    default_schema: &str,
) -> Option<bool> {
    let index = candidate.index;
    let table = table_identity(index);
    let schema = table
        .strip_suffix(relation_suffix_key(table))
        .and_then(|prefix| prefix.strip_suffix('.'))
        .map_or_else(|| default_schema.to_owned(), relation_suffix_name);
    let key = (schema, relation_suffix_name(table));
    let relation = state.relations.get(&key)?;
    let survives = |stored: &SchemaIndex| {
        stored.proven
            && stored.provenance.file == candidate.rel
            && stored.provenance.line == index.line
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
