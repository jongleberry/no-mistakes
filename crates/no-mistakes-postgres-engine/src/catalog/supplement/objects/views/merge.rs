use super::super::super::table::Comparison;
use super::super::view_definition::ViewDefinition;
use crate::catalog::snapshot::{SnapshotIndex, SnapshotTable, SnapshotView};
use crate::catalog::CatalogViewColumn;
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaRelation, SchemaRelationKind,
    SchemaState,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn reconcile_view(
    relation: &SchemaRelation,
    baseline: &mut SnapshotView,
    candidate: &SnapshotView,
    migration_definition: Option<&str>,
    state: &SchemaState,
    pg_catalog_relations: Option<&BTreeSet<String>>,
    context: &mut Comparison<'_>,
) -> bool {
    let migration_kind = migration_kind(relation);
    context.record(
        ("view", None),
        None,
        &relation.provenance,
        "relationKind",
        &Some(migration_kind),
        &Some(snapshot_kind(candidate.materialized)),
    );
    if migration_kind != snapshot_kind(candidate.materialized) {
        return false;
    }
    let provenance = relation
        .comment_provenance
        .as_ref()
        .unwrap_or(&relation.provenance);
    context.record(
        ("view", None),
        None,
        provenance,
        "comment",
        &relation.comment,
        &candidate.comment,
    );
    let definitions_match = migration_definition.is_none_or(|migration| {
        let migration_definition = ViewDefinition {
            definition: migration,
            schema: &relation.schema,
            state,
            pg_catalog_relations,
        };
        let observed_definition = ViewDefinition {
            definition: &candidate.definition,
            schema: &relation.schema,
            state,
            pg_catalog_relations,
        };
        let matches = migration_definition == observed_definition;
        context.record(
            ("view", None),
            None,
            &relation.provenance,
            "definition",
            &migration_definition,
            &observed_definition,
        );
        matches
    });
    if migration_definition.is_none() {
        baseline.definition.clone_from(&candidate.definition);
    }
    if definitions_match {
        reconcile_columns(relation, baseline, candidate, context);
    }
    merge_indexes(relation, baseline, candidate, context);
    definitions_match && candidate.columns.is_some()
}

fn reconcile_columns(
    relation: &SchemaRelation,
    baseline: &mut SnapshotView,
    candidate: &SnapshotView,
    context: &mut Comparison<'_>,
) {
    if let Some(observed) = &candidate.columns {
        if let Some(proven) = &baseline.columns {
            if !equivalent_columns(proven, observed) {
                context.record(
                    ("view", None),
                    Some(Category::Columns),
                    &relation.provenance,
                    "columns",
                    proven,
                    observed,
                );
            }
        } else {
            baseline.columns = Some(observed.clone());
        }
    }
}

fn equivalent_columns(
    proven: &BTreeMap<String, CatalogViewColumn>,
    observed: &BTreeMap<String, CatalogViewColumn>,
) -> bool {
    proven.len() == observed.len()
        && proven.iter().all(|(name, column)| {
            observed.get(name).is_some_and(|supplied| {
                column.ordinal_position == supplied.ordinal_position
                    && super::super::super::columns::equivalent_type(
                        &column.data_type,
                        &supplied.data_type,
                    )
            })
        })
}

fn merge_indexes(
    relation: &SchemaRelation,
    baseline: &mut SnapshotView,
    candidate: &SnapshotView,
    context: &mut Comparison<'_>,
) {
    let Some(candidate_indexes) = candidate.indexes.clone() else {
        baseline.indexes = proven_indexes(relation);
        return;
    };
    let mut baseline_table = SnapshotTable {
        indexes: proven_indexes(relation).unwrap_or_default(),
        ..Default::default()
    };
    let candidate_table = SnapshotTable {
        indexes: candidate_indexes,
        ..Default::default()
    };
    super::super::super::indexes::merge(relation, &mut baseline_table, &candidate_table, context);
    baseline.indexes = Some(baseline_table.indexes);
}

pub(super) fn availability(
    relation: &SchemaRelation,
    observed: bool,
    columns_reconciled: bool,
    baseline: Option<&SnapshotView>,
) -> BTreeSet<Category> {
    let mut available = BTreeSet::new();
    if !observed {
        return available;
    }
    available.extend(
        Category::ALL
            .into_iter()
            .filter(|category| relation.coverage.category(*category).is_proven()),
    );
    if columns_reconciled {
        available.insert(Category::Columns);
    }
    if baseline.is_some_and(|view| view.indexes.is_some()) {
        available.insert(Category::Indexes);
    }
    available
}

fn proven_indexes(relation: &SchemaRelation) -> Option<BTreeMap<String, SnapshotIndex>> {
    relation.coverage.indexes.is_proven().then(|| {
        relation
            .indexes
            .values()
            .map(|index| {
                let mut converted = crate::catalog::from_state::convert_index(index);
                super::super::super::coverage::record_view_migration_index(&mut converted, index);
                (pg_quote_ident(&index.name), converted)
            })
            .collect()
    })
}

pub(super) fn migration_kind(relation: &SchemaRelation) -> &'static str {
    if relation.kind == SchemaRelationKind::MaterializedView {
        "materialized view"
    } else {
        "view"
    }
}

fn snapshot_kind(materialized: bool) -> &'static str {
    if materialized {
        "materialized view"
    } else {
        "view"
    }
}
