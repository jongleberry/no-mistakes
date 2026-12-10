use super::table::Comparison;
use crate::catalog::snapshot::SnapshotTable;
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Category, SchemaRelation};

pub(super) fn ignore_ambiguous_legacy_default(
    baseline: &SnapshotTable,
    candidate: &mut SnapshotTable,
) {
    if let Some((known, supplied)) = baseline
        .physical_partition
        .as_ref()
        .zip(candidate.physical_partition.as_mut())
    {
        if known.default_only == Some(false)
            && known.default_only_direct_child != Some(false)
            && !supplied.default_only_requires_leaf
            && supplied.default_only == Some(true)
        {
            supplied.default_only_direct_child = supplied.default_direct_only();
            supplied.default_only = None;
        }
    }
}

pub(super) fn merge(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    candidate: &SnapshotTable,
    context: &mut Comparison<'_>,
) {
    let category = Some(Category::Partitions);
    if relation.coverage.partitions.is_proven() {
        context.record(
            ("table", None),
            category,
            &relation.provenance,
            "partitionOf",
            &baseline.partition_of,
            &candidate.partition_of,
        );
        let mut known = baseline.inherited_from.clone();
        known.sort();
        let mut supplied = candidate.inherited_from.clone();
        supplied.sort();
        context.record(
            ("table", None),
            category,
            &relation.provenance,
            "inheritedFrom",
            &known,
            &supplied,
        );
        if let (Some(known), Some(supplied)) = (baseline.has_descendants, candidate.has_descendants)
        {
            context.record(
                ("table", None),
                category,
                &relation.provenance,
                "hasDescendants",
                &known,
                &supplied,
            );
        }
        if let (Some(known), Some(supplied)) = (
            &mut baseline.physical_partition,
            &candidate.physical_partition,
        ) {
            if crate::catalog::normalize_expression(&known.key)
                != crate::catalog::normalize_expression(&supplied.key)
            {
                context.record(
                    ("table", None),
                    category,
                    &relation.provenance,
                    "partitionKey",
                    &known.key,
                    &supplied.key,
                );
            }
            let leaf_drift = known
                .default_only
                .zip(supplied.default_only)
                .filter(|(known, supplied)| known != supplied)
                .map(|(known, supplied)| ("defaultOnly", known, supplied));
            let direct_drift = known
                .default_direct_only()
                .zip(supplied.default_direct_only())
                .map(|(known, supplied)| ("defaultOnlyDirectChild", known, supplied));
            if let Some((field, known_default, supplied_default)) = leaf_drift.or(direct_drift) {
                context.record(
                    ("table", None),
                    category,
                    &relation.provenance,
                    field,
                    &known_default,
                    &supplied_default,
                );
            }
            known.default_only_direct_child = known
                .default_direct_only()
                .or_else(|| supplied.default_direct_only());
            known.default_only = known.default_only.or_else(|| supplied.default_leaf_only());
        }
        baseline.has_descendants = baseline.has_descendants.or(candidate.has_descendants);
    } else {
        if baseline.relation_kind.is_empty() {
            baseline.relation_kind.clone_from(&candidate.relation_kind);
        }
        baseline.partition_of.clone_from(&candidate.partition_of);
        baseline
            .inherited_from
            .clone_from(&candidate.inherited_from);
        baseline.has_descendants = candidate.has_descendants;
        baseline
            .physical_partition
            .clone_from(&candidate.physical_partition);
    }
    baseline.omitted_partition_leaves = candidate.omitted_partition_leaves;
}

#[cfg(test)]
mod tests;
