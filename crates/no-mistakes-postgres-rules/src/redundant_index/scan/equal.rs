use super::super::migration_definitions::Origin;
use super::super::redundancy::{coverage, expression_pair, LiveIndex};
use super::Comparison;
use no_mistakes_postgres_sql::{
    idents::{relation_suffix_name, truncate_identifier},
    SchemaIndex,
};

mod projection;
pub(super) use projection::project;
use projection::Projection;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Blocker<'a> {
    order: usize,
    pub(super) line: usize,
    pub(super) file: &'a str,
}

impl Projection {
    fn blocker<'a>(&self, file: &'a str, line: usize) -> Blocker<'a> {
        Blocker {
            order: self.order[file],
            file,
            line,
        }
    }
}

// The session determines which statement ran. The schema projection also
// knows about relation-name collisions and automatic partition attachment.
pub(super) fn compare<'s>(
    index: &LiveIndex<'_>,
    other: &LiveIndex<'_>,
    resolve: &impl Fn(&LiveIndex<'_>) -> Option<Resolved<'s>>,
) -> Option<Comparison<'s>> {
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
    if super::unbound_predicate(index, other) {
        return Some(Comparison::Predicate);
    }
    Some(if short.proven && long.proven {
        Comparison::Known(kind)
    } else {
        Comparison::Unknown(short.blocker.into_iter().chain(long.blocker).min())
    })
}

pub(super) struct Resolved<'a> {
    pub(super) relation: Option<(&'a str, &'a str)>,
    blocker: Option<Blocker<'a>>,
    proven: bool,
    pub(super) protected: bool,
}

// SQL replay binds an unqualified statement to its active search path.
// The configured catalog schema cannot tell us where the index was created.
pub(super) fn resolve<'a>(
    projection: &'a Projection,
    candidate: &LiveIndex<'_>,
    origin: &'a Origin,
) -> Option<Resolved<'a>> {
    // A replay gap at creation differs from a proven drop or a skipped
    // IF NOT EXISTS, even if replay has no index at the original site.
    let blocker = match origin {
        Origin::Uncertain(Some(site)) => Some(projection.blocker(&site.file, site.line)),
        _ => None,
    };
    if let Some(((file, _), line)) = projection
        .gaps
        .get_key_value(&(candidate.rel.clone(), candidate.index.line))
    {
        return Some(Resolved {
            blocker: blocker
                .into_iter()
                .chain([projection.blocker(file, *line)])
                .min(),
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
            let named = name.as_ref().is_none_or(|n| item.index.name == *n);
            let rename = item.index.renamed_at.as_deref().filter(|_| !named);
            let changes = item
                .index
                .invalidated_at
                .as_deref()
                .into_iter()
                .chain(rename);
            Some(Resolved {
                relation: Some((&item.schema, &item.table)),
                blocker: blocker
                    .into_iter()
                    .chain(changes.map(|site| projection.blocker(&site.file, site.line)))
                    .min(),
                proven: matches!(origin, Origin::Proven) && item.index.proven && named,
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

pub(super) fn message(relation: Comparison<'_>, key: &str, other: &str) -> String {
    match relation {
        Comparison::Predicate => {
            format!("{key}: cannot verify predicate function equivalence with {other}")
        }
        Comparison::Expression => {
            format!("{key}: cannot verify expression key equivalence with {other}")
        }
        Comparison::Unknown(site) => {
            let cause = site
                .map(|s| crate::replay_cause(s.file, s.line))
                .unwrap_or_default();
            format!("{key}: SQL replay cannot verify whether this index and {other} survive on the same table{cause}")
        }
        Comparison::Known(_) => unreachable!("proven comparisons have a redundancy finding"),
    }
}
