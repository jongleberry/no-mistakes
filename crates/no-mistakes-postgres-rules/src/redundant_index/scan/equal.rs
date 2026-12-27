use super::super::redundancy::{coverage, expression_pair, LiveIndex};
use super::super::{MigrationRunner, RunnerSession, RunnerTransaction};
use super::Comparison;
use no_mistakes_postgres_sql::{
    idents::{relation_suffix_name, truncate_identifier},
    schema_state::{SchemaCoverageCategory, SchemaIndex, SchemaState},
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::{collections::BTreeMap, path::Path};

pub(super) struct Projection {
    gaps: std::collections::BTreeSet<(String, usize)>,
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
    let state = SchemaState::for_index_comparison(
        &refs,
        runner.session == RunnerSession::Shared,
        runner.transaction == RunnerTransaction::PerFile,
    );
    let mut gaps: std::collections::BTreeSet<_> = state
        .opaque_statements
        .into_iter()
        .filter(|gap| gap.categories.contains(&SchemaCoverageCategory::Indexes))
        .map(|gap| (gap.file, gap.line))
        .collect();
    // Failed SQL chunks count in schema ordinals but can be absent from
    // the parsed index list. Never bind a later index to a shifted ordinal.
    for (file, facts) in &files {
        if let Some(first) = facts
            .unanalyzable_statements
            .iter()
            .map(|gap| gap.line)
            .min()
        {
            gaps.extend(
                facts
                    .indexes
                    .iter()
                    .filter(|i| i.line >= first)
                    .map(|i| (file.clone(), i.line)),
            );
        }
    }
    let mut projection = Projection {
        gaps,
        by_file: BTreeMap::new(),
    };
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
pub(super) fn compare<'s>(
    index: &LiveIndex<'_>,
    other: &LiveIndex<'_>,
    resolve: &impl Fn(&LiveIndex<'_>) -> Option<Resolved<'s>>,
) -> Option<Comparison> {
    let expression = index.index.columns.iter().any(|key| key.name.is_none());
    if !expression {
        coverage(index.index, other.index, true)?;
    }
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
    if short
        .relation
        .zip(long.relation)
        .is_some_and(|(a, b)| a != b)
    {
        return None;
    }
    if expression {
        return expression_pair(index.index, other.index, long.protected)
            .then_some(Comparison::Expression);
    }
    let kind = coverage(index.index, other.index, long.protected)?;
    if index.index.unbound_predicate_call || other.index.unbound_predicate_call {
        return Some(Comparison::Predicate);
    }
    Some(if short.proven && long.proven {
        Comparison::Known(kind)
    } else {
        Comparison::Unknown
    })
}

pub(super) struct Resolved<'a> {
    pub(super) relation: Option<(&'a str, &'a str)>,
    proven: bool,
    pub(super) protected: bool,
}

// SQL replay binds an unqualified statement to its active search path.
// The configured catalog schema cannot tell us where the index was created.
pub(super) fn resolve<'a>(
    projection: &'a Projection,
    candidate: &LiveIndex<'_>,
    proven: bool,
) -> Option<Resolved<'a>> {
    // A replay gap at creation differs from a proven drop or a skipped
    // IF NOT EXISTS, even if replay has no index at the original site.
    if projection
        .gaps
        .contains(&(candidate.rel.clone(), candidate.index.line))
    {
        return Some(Resolved {
            relation: None,
            proven: false,
            protected: false,
        });
    }
    let creations = projection
        .by_file
        .get(&candidate.rel)?
        .get(&candidate.index.source_order)?;
    // A rename changes the owning relation, but preserves the creation
    // statement. Prefer the explicitly named index over partition copies.
    let name = candidate.index.name.as_deref().map(relation_suffix_name);
    creations
        .iter()
        .filter(|item| {
            name.as_ref().is_none_or(|n| n == &item.index.name) || item.index.partition_of.is_none()
        })
        .filter_map(|item| {
            Some(Resolved {
                relation: Some((&item.schema, &item.table)),
                proven: proven
                    && item.index.proven
                    && name.as_ref().is_none_or(|n| item.index.name == *n),
                protected: protected(candidate, &item.index)?,
            })
        })
        .max_by_key(|item| item.proven)
}

fn protected(candidate: &LiveIndex<'_>, stored: &SchemaIndex) -> Option<bool> {
    let index = candidate.index;
    if stored.unique != index.unique
        || stored.include_columns != index.include_columns
        || stored.keys.len() != index.columns.len()
        || !stored
            .keys
            .iter()
            .zip(&index.columns)
            .all(|(a, b)| a.column == b.name)
    {
        return None;
    }
    let Some(_) = &index.name else {
        return (stored.constraint_backed && stored.unique).then_some(true);
    };
    Some(stored.constraint_backed || stored.attached_partition()?)
}
