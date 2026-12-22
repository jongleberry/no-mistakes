use super::{columns, constraints, indexes, partitions, CatalogConflict};
use crate::catalog::snapshot::{SnapshotTable, SnapshotView};
use no_mistakes_postgres_sql::schema_state::PartitionParent;
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaProvenance, SchemaRelation,
    SchemaRelationKind,
};
use serde::Serialize;
use serde_json::json;
use std::collections::BTreeSet;

pub(super) fn merge(
    relation: &SchemaRelation,
    baseline: &mut SnapshotTable,
    candidate: Option<&SnapshotTable>,
    view: Option<&SnapshotView>,
    scopes: (Option<&str>, Option<&str>),
    omitted_partition_leaf: bool,
    conflicts: &mut Vec<CatalogConflict>,
) -> BTreeSet<Category> {
    let schema = pg_quote_ident(&relation.schema);
    let relation_name = format!("{schema}.{}", pg_quote_ident(&relation.name));
    let mut context = Comparison::new(relation_name, conflicts);
    let candidate_kind = candidate
        .map(|table| effective_kind(&table.relation_kind))
        .or_else(|| {
            view.map(|view| {
                if view.materialized {
                    "materialized view"
                } else {
                    "view"
                }
            })
        });
    if candidate_kind.is_some() || !omitted_partition_leaf {
        context.record(
            ("table", None),
            None,
            &relation.provenance,
            "relationKind",
            &Some(baseline.relation_kind.as_str()),
            &candidate_kind,
        );
    }
    let Some(candidate) = candidate.filter(|candidate| {
        effective_kind(&candidate.relation_kind) == effective_kind(&baseline.relation_kind)
            || !relation.coverage.partitions.is_proven()
    }) else {
        if candidate.is_some() || view.is_some() {
            return Category::ALL
                .into_iter()
                .filter(|category| {
                    super::coverage::replay(relation, *category)
                        || (*category == Category::Rls && baseline.row_security.is_some())
                })
                .collect();
        }
        return BTreeSet::new();
    };
    if relation.coverage.table_comments.is_proven() {
        context.record(
            ("table", None),
            None,
            relation.table_comment_origin(),
            "comment",
            &baseline.comment,
            &candidate.comment,
        );
    } else {
        baseline.comment.clone_from(&candidate.comment);
    }
    columns::merge(relation, baseline, candidate, scopes, &mut context);
    constraints::merge(relation, baseline, candidate, &mut context);
    indexes::merge_table(relation, baseline, candidate, scopes.0, &mut context);
    partitions::merge(relation, baseline, candidate, &mut context);
    if relation.coverage.triggers.is_proven() {
        super::triggers::merge(relation, baseline, candidate, scopes.0, &mut context);
    } else {
        baseline.triggers.clone_from(&candidate.triggers);
    }
    match (&baseline.row_security, &candidate.row_security) {
        (Some(base), Some(cand))
            if (base.enabled, base.forced, &base.policies)
                != (cand.enabled, cand.forced, &cand.policies) =>
        {
            let origin = relation.row_security_provenance.as_ref();
            context.record(
                ("table", None),
                Some(Category::Rls),
                origin.unwrap_or(&relation.provenance),
                "rowSecurity",
                &baseline.row_security,
                &candidate.row_security,
            );
        }
        (None, Some(_)) => baseline.row_security.clone_from(&candidate.row_security),
        _ => {}
    }

    let mut available = BTreeSet::from(Category::ALL);
    if candidate.columns.is_none() && !relation.coverage.column_comments.is_proven() {
        available.remove(&Category::ColumnComments);
    }
    if baseline.columns.is_none() {
        available.remove(&Category::Columns);
    }
    if baseline.row_security.is_none() {
        available.remove(&Category::Rls);
    }
    available
}

fn effective_kind(kind: &str) -> &str {
    if kind.is_empty() {
        "table"
    } else {
        kind
    }
}

pub(super) fn catalog_may_omit(
    relation: &SchemaRelation,
    omitted_leaves: impl Fn(PartitionParent<'_>) -> Option<u32>,
) -> bool {
    if relation.may_be_absent() {
        // A missing candidate is conclusive only when every possible definition
        // would have its own catalog entry.
        return relation.has_foreign_table_candidate()
            || relation
                .possible_partition_leaf_parents()
                .any(|parent| omitted_leaves(parent) != Some(0));
    }
    let parent_omits = relation
        .partition_of
        .as_ref()
        .and_then(|(schema, name)| omitted_leaves(PartitionParent::Replayed { schema, name }));
    catalog_omits_partition_leaf(relation, parent_omits)
}

// The catalog generator retains subpartitioned tables and leaves with local keys.
fn catalog_omits_partition_leaf(
    relation: &SchemaRelation,
    parent_omitted_leaves: Option<u32>,
) -> bool {
    parent_omitted_leaves != Some(0)
        && relation.partition_of.is_some()
        && relation.kind == SchemaRelationKind::Table
        && relation.coverage.partitions.is_proven()
        && relation.primary_key.is_none()
        && !super::leaf_keys::has_local_key(relation)
}

pub(super) struct Comparison<'a> {
    relation: String,
    conflicts: &'a mut Vec<CatalogConflict>,
}

impl<'a> Comparison<'a> {
    pub(super) fn new(relation: String, conflicts: &'a mut Vec<CatalogConflict>) -> Self {
        Self {
            relation,
            conflicts,
        }
    }

    pub(super) fn conflicts_len(&self) -> usize {
        self.conflicts.len()
    }

    pub(super) fn record<T: Serialize + PartialEq>(
        &mut self,
        object: (&str, Option<&str>),
        category: Option<Category>,
        migration: &SchemaProvenance,
        field: &'static str,
        migration_value: &T,
        catalog_value: &T,
    ) {
        if migration_value != catalog_value {
            let (kind, name) = object;
            let object = name.map_or_else(
                || format!("{kind}:{}", self.relation),
                |name| format!("{kind}:{}.{name}", self.relation),
            );
            self.conflicts.push(CatalogConflict {
                object,
                relation: self.relation.clone(),
                category,
                migration: migration.clone(),
                field,
                migration_value: json!(migration_value),
                catalog_value: json!(catalog_value),
            });
        }
    }
}

#[cfg(test)]
mod tests;
