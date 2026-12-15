use super::super::super::table::Comparison;
use super::super::view_definition::ViewDefinition;
use crate::catalog::snapshot::{SnapshotIndex, SnapshotView};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaRelation, SchemaRelationKind,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn reconcile_view(
    relation: &SchemaRelation,
    baseline: &mut SnapshotView,
    candidate: &SnapshotView,
    migration_definition: Option<ViewDefinition<'_>>,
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
    if relation.coverage.table_comments.is_proven() {
        context.record(
            ("view", None),
            None,
            relation
                .comment_provenance
                .as_ref()
                .unwrap_or(&relation.provenance),
            "comment",
            &relation.comment,
            &candidate.comment,
        );
    }
    let definitions_match = migration_definition.as_ref().is_none_or(|migration| {
        let observed_definition = ViewDefinition {
            definition: &candidate.definition,
            ..*migration
        };
        let matches = *migration == observed_definition;
        context.record(
            ("view", None),
            None,
            &relation.provenance,
            "definition",
            migration,
            &observed_definition,
        );
        matches
    });
    if migration_definition.is_none() {
        baseline.definition.clone_from(&candidate.definition);
    }
    definitions_match && candidate.columns.is_some()
}

pub(super) fn merge_indexes(
    relation: &SchemaRelation,
    baseline: &mut SnapshotView,
    candidate: &SnapshotView,
    observed_schema: Option<&str>,
    resolved: &BTreeSet<String>,
    context: &mut Comparison<'_>,
) {
    use super::super::super::indexes;
    if migration_kind(relation) != snapshot_kind(candidate.materialized) {
        return;
    }
    let Some(candidate_indexes) = candidate.indexes.as_ref() else {
        baseline.indexes = proven_indexes(relation);
        return;
    };
    let mut baseline_indexes = proven_indexes(relation).unwrap_or_default();
    let column_type = |name: &str, index: &no_mistakes_postgres_sql::SchemaIndex| {
        let observed = candidate.columns.as_ref()?.get(name)?;
        indexes::matching_column_type(
            relation,
            name,
            &observed.data_type,
            observed_schema,
            resolved.contains(name),
            candidate.visible_varchar_comparison,
            index.operator_schema.as_deref(),
        )
    };
    indexes::merge(
        relation,
        &mut baseline_indexes,
        candidate_indexes,
        column_type,
        context,
    );
    baseline.indexes = Some(baseline_indexes);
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
