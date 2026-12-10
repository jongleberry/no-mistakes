use super::{columns, constraints, indexes, partitions, CatalogConflict};
use crate::catalog::snapshot::{SnapshotTable, SnapshotView};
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
    catalog_schema: Option<&str>,
    parent_omitted_leaves: Option<u32>,
    conflicts: &mut Vec<CatalogConflict>,
) -> BTreeSet<Category> {
    let relation_name = format!(
        "{}.{}",
        pg_quote_ident(&relation.schema),
        pg_quote_ident(&relation.name)
    );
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
    if candidate_kind.is_some() || !catalog_omits_partition_leaf(relation, parent_omitted_leaves) {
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
    let provenance = relation
        .comment_provenance
        .as_ref()
        .unwrap_or(&relation.provenance);
    context.record(
        ("table", None),
        None,
        provenance,
        "comment",
        &baseline.comment,
        &candidate.comment,
    );
    columns::merge(relation, baseline, candidate, &mut context);
    constraints::merge(relation, baseline, candidate, &mut context);
    indexes::merge(relation, baseline, candidate, &mut context);
    partitions::merge(relation, baseline, candidate, &mut context);
    if relation.coverage.triggers.is_proven() {
        super::triggers::merge(relation, baseline, candidate, catalog_schema, &mut context);
    } else {
        baseline.triggers.clone_from(&candidate.triggers);
    }
    if baseline.row_security.is_some() {
        if candidate.row_security.is_some() {
            context.record(
                ("table", None),
                Some(Category::Rls),
                relation
                    .row_security_provenance
                    .as_ref()
                    .unwrap_or(&relation.provenance),
                "rowSecurity",
                &baseline.row_security,
                &candidate.row_security,
            );
        }
    } else {
        baseline.row_security.clone_from(&candidate.row_security);
    }

    let mut available = BTreeSet::from(Category::ALL);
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

// Absence is conclusive only when every candidate parent accounts for omitted leaves.
pub(super) fn catalog_can_confirm_absence(
    relation: &SchemaRelation,
    omitted_leaves: impl Fn(&(String, String)) -> Option<u32>,
) -> bool {
    relation.may_be_absent()
        && !relation.has_unresolved_partition_parent()
        && relation
            .partition_of
            .iter()
            .chain(&relation.possible_replacement_parents)
            .all(|parent| omitted_leaves(parent) == Some(0))
}

// The catalog generator retains subpartitioned tables and leaves with local keys.
// Replay leaves inherited constraints unknown and still records explicit local keys.
pub(super) fn catalog_omits_partition_leaf(
    relation: &SchemaRelation,
    parent_omitted_leaves: Option<u32>,
) -> bool {
    let possible_unresolved_parent =
        relation.may_be_absent() && relation.has_unresolved_partition_parent();
    parent_omitted_leaves != Some(0)
        && (relation.partition_of.is_some() || possible_unresolved_parent)
        && relation.kind == SchemaRelationKind::Table
        && (relation.coverage.partitions.is_proven()
            || possible_unresolved_parent
            || relation.may_be_absent() && relation.coverage.partitions.allows_only_removal())
        && relation.primary_key.is_none()
        && relation.foreign_keys.is_empty()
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
