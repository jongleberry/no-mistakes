use super::super::table::Comparison;
use super::super::CatalogConflict;
use super::{view_definition::ViewDefinition, ObjectOverlay};
use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::{Snapshot, SnapshotTable, SnapshotView};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaRelation, SchemaRelationKind, SchemaState,
};
use std::collections::BTreeSet;

pub(super) fn reconcile(
    state: &SchemaState,
    scope: Option<&str>,
    sql: &mut Snapshot,
    source: &mut Snapshot,
    conflicts: &mut Vec<CatalogConflict>,
    skipped_objects: &mut super::super::skip::SkippedObjects,
    overlay: &mut ObjectOverlay,
) {
    let enum_types = state.enums.keys().cloned().collect::<BTreeSet<_>>();
    for ((relation_schema, name), relation) in &state.relations {
        if !matches!(
            relation.kind,
            SchemaRelationKind::View | SchemaRelationKind::MaterializedView
        ) || sql
            .schema
            .as_deref()
            .is_some_and(|selected| relation_schema != selected)
            || scope.is_some_and(|selected| relation_schema != selected)
        {
            continue;
        }
        let key = format_relation_key(relation_schema, name, sql.schema.as_deref());
        let Some(baseline) = sql.views.get_mut(&key) else {
            continue;
        };
        let observed_key = format_relation_key(relation_schema, name, scope);
        let candidate_view = source.views.remove(&observed_key);
        let candidate_table = source.tables.remove(&observed_key);
        let relation_name = format!(
            "{}.{}",
            pg_quote_ident(relation_schema),
            pg_quote_ident(name)
        );
        let start = conflicts.len();
        let mut context = Comparison::new(relation_name, conflicts);
        let present = candidate_view.is_some() || candidate_table.is_some();
        context.record(
            ("view", None),
            None,
            &relation.provenance,
            "presence",
            &true,
            &present,
        );
        if let Some(candidate) = candidate_table.as_ref() {
            let kind = if candidate.relation_kind.is_empty() {
                "table"
            } else {
                candidate.relation_kind.as_str()
            };
            context.record(
                ("view", None),
                None,
                &relation.provenance,
                "relationKind",
                &Some(view_kind(baseline.materialized)),
                &Some(kind),
            );
        }
        if let Some(candidate) = candidate_view.as_ref() {
            reconcile_view(relation, baseline, candidate, &enum_types, &mut context);
        }
        if start != context.conflicts_len() {
            skipped_objects.record_object("views", &key);
            overlay.tables.insert(key.clone(), candidate_table);
            overlay.views.insert(key.clone(), candidate_view);
        }
    }
}

fn reconcile_view(
    relation: &SchemaRelation,
    baseline: &mut SnapshotView,
    candidate: &SnapshotView,
    enum_types: &BTreeSet<(String, String)>,
    context: &mut Comparison<'_>,
) {
    let migration_kind = view_kind(baseline.materialized);
    context.record(
        ("view", None),
        None,
        &relation.provenance,
        "relationKind",
        &Some(migration_kind),
        &Some(view_kind(candidate.materialized)),
    );
    if migration_kind != view_kind(candidate.materialized) {
        return;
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
        &baseline.comment,
        &candidate.comment,
    );
    context.record(
        ("view", None),
        None,
        &relation.provenance,
        "definition",
        &ViewDefinition {
            definition: &baseline.definition,
            schema: &relation.schema,
            enum_types,
        },
        &ViewDefinition {
            definition: &candidate.definition,
            schema: &relation.schema,
            enum_types,
        },
    );
    if baseline.columns.is_none() {
        baseline.columns.clone_from(&candidate.columns);
    }
    merge_indexes(relation, baseline, candidate, context);
}

fn merge_indexes(
    relation: &SchemaRelation,
    baseline: &mut SnapshotView,
    candidate: &SnapshotView,
    context: &mut Comparison<'_>,
) {
    let Some(candidate_indexes) = candidate.indexes.clone() else {
        baseline.indexes = None;
        return;
    };
    let Some(baseline_indexes) = baseline.indexes.take() else {
        baseline.indexes = Some(candidate_indexes);
        return;
    };
    if !relation.coverage.indexes.is_proven() {
        baseline.indexes = Some(candidate_indexes);
        return;
    }
    let mut baseline_table = SnapshotTable {
        indexes: baseline_indexes,
        ..Default::default()
    };
    let candidate_table = SnapshotTable {
        indexes: candidate_indexes,
        ..Default::default()
    };
    super::super::indexes::merge(relation, &mut baseline_table, &candidate_table, context);
    baseline.indexes = Some(baseline_table.indexes);
}

fn view_kind(materialized: bool) -> &'static str {
    if materialized {
        "materialized view"
    } else {
        "view"
    }
}
