use super::super::table::Comparison;
use super::super::CatalogConflict;
use super::{view_definition::ViewDefinition, ReconciledObjects, ReconciledView};
use crate::catalog::from_state::format_relation_key;
use crate::catalog::snapshot::Snapshot;
use no_mistakes_postgres_sql::{idents::pg_quote_ident, SchemaRelationKind, SchemaState};
use std::collections::BTreeSet;

mod column_type;
mod merge;

pub(super) fn reconcile(
    state: &SchemaState,
    scope: Option<&str>,
    sql: &mut Snapshot,
    source: &mut Snapshot,
    conflicts: &mut Vec<CatalogConflict>,
    skipped_objects: &mut super::super::skip::SkippedObjects,
    pg_catalog_relations: Option<&BTreeSet<String>>,
) -> ReconciledObjects {
    let mut reconciled = ReconciledObjects::default();
    let mut normalizer = column_type::TypeNormalizer::default();
    for ((relation_schema, name), relation) in &state.relations {
        if relation.temporary || relation_schema == "pg_temp" {
            continue;
        }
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
        let observed_key = format_relation_key(relation_schema, name, scope);
        let projected = sql.views.remove(&key);
        let projected_definition = projected
            .as_ref()
            .map(|baseline| baseline.definition.clone())
            .filter(|definition| !definition.is_empty());
        let mut candidate_view = source.views.remove(&observed_key);
        let candidate_table = source.tables.remove(&observed_key);
        let relation_name = format!(
            "{}.{}",
            pg_quote_ident(relation_schema),
            pg_quote_ident(name)
        );
        let start = conflicts.len();
        let mut context = Comparison::new(relation_name, conflicts);
        let present = candidate_view.is_some() || candidate_table.is_some();
        let presence_proven = relation
            .view
            .as_ref()
            .is_none_or(|view| view.has_proven_presence());
        if presence_proven {
            context.record(
                ("view", None),
                None,
                &relation.provenance,
                "presence",
                &true,
                &present,
            );
        }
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
                &Some(merge::migration_kind(relation)),
                &Some(kind),
            );
        }
        let has_replayed_view = projected.is_some();
        let mut baseline = projected.or_else(|| candidate_view.clone());
        let columns_reconciled = if let (Some(baseline), Some(candidate)) =
            (baseline.as_mut(), candidate_view.as_ref())
        {
            let columns_reconciled = merge::reconcile_view(
                relation,
                baseline,
                candidate,
                projected_definition
                    .as_deref()
                    .map(|definition| ViewDefinition {
                        definition,
                        schema: &relation.schema,
                        state,
                        pg_catalog_relations,
                    }),
                &mut context,
            );
            let resolved = if columns_reconciled && has_replayed_view {
                column_type::reconcile_columns(
                    relation,
                    baseline,
                    candidate,
                    (scope, sql.schema.as_deref()),
                    &mut normalizer,
                    &mut context,
                )
            } else {
                BTreeSet::new()
            };
            merge::merge_indexes(
                relation,
                baseline,
                candidate,
                scope,
                &resolved,
                &mut context,
            );
            columns_reconciled
        } else {
            false
        };
        let observed_comment = candidate_view
            .as_ref()
            .filter(|candidate| {
                !relation.coverage.table_comments.is_proven()
                    && source.coverage == crate::CatalogCoverage::Complete
                    && candidate.materialized
                        == (relation.kind == SchemaRelationKind::MaterializedView)
                    && start == context.conflicts_len()
            })
            .map(|candidate| candidate.comment.clone());
        let comment_resolved = observed_comment.is_some();
        if let Some(view) = baseline.as_mut() {
            view.comment = observed_comment.unwrap_or_else(|| relation.comment.clone());
            view.materialized = relation.kind == SchemaRelationKind::MaterializedView;
            if let Some(candidate) = candidate_view.as_mut().filter(|candidate| {
                candidate.materialized && view.materialized && candidate.indexes.is_none()
            }) {
                candidate.indexes.clone_from(&view.indexes);
            }
        }
        if let Some(view) = baseline {
            sql.views.insert(key.clone(), view);
        }
        let excluded_by_observation =
            !presence_proven && !present && source.coverage == crate::CatalogCoverage::Complete;
        if start != context.conflicts_len() || excluded_by_observation {
            skipped_objects.record_object("views", &key);
        }
        reconciled
            .overlay
            .tables
            .insert(key.clone(), candidate_table);
        reconciled.overlay.views.insert(key.clone(), candidate_view);
        let mut available =
            merge::availability(relation, present, columns_reconciled, sql.views.get(&key));
        if comment_resolved {
            available.insert(no_mistakes_postgres_sql::SchemaCoverageCategory::TableComments);
        }
        reconciled.views.insert(
            (relation_schema.clone(), name.clone()),
            ReconciledView {
                available,
                observed: present,
            },
        );
    }
    reconciled
}
