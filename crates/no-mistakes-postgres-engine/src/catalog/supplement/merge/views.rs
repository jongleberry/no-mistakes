use super::super::{indexes, table::Comparison};
use crate::catalog::snapshot::{Snapshot, SnapshotIndex, SnapshotTable, SnapshotView};
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, SchemaCoverageCategory as Category, SchemaRelation, SchemaRelationKind,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct MergedView {
    pub(super) sql: Option<SnapshotView>,
    pub(super) database_table: Option<SnapshotTable>,
    pub(super) database_view: Option<SnapshotView>,
    pub(super) remove_database_view: bool,
    pub(super) available: BTreeSet<Category>,
    pub(super) observed: bool,
}

pub(super) fn merge(
    relation: &SchemaRelation,
    projected: Option<SnapshotView>,
    source: &mut Snapshot,
    observed_key: &str,
    conflicts: &mut Vec<super::super::CatalogConflict>,
) -> MergedView {
    let observed_table = source.tables.remove(observed_key);
    let observed_view = source.views.remove(observed_key);
    let relation_name = format!(
        "{}.{}",
        pg_quote_ident(&relation.schema),
        pg_quote_ident(&relation.name)
    );
    let mut context = Comparison::new(relation_name, conflicts);
    let migration_kind = Some(view_kind(relation));
    let observed_kind = observed_table
        .as_ref()
        .map(|table| table.relation_kind.as_str())
        .or_else(|| observed_view.as_ref().map(view_snapshot_kind));
    context.record(
        ("view", None),
        None,
        &relation.provenance,
        "relationKind",
        &migration_kind,
        &observed_kind,
    );

    let projected_definition = projected.as_ref().map(|view| view.definition.clone());
    let mut sql = projected.or_else(|| observed_view.clone());
    if let Some(view) = sql.as_mut() {
        if let Some(observed) = observed_view.as_ref() {
            if let Some(migration_definition) = projected_definition.as_ref() {
                if !definitions_match(migration_definition, &observed.definition) {
                    context.record(
                        ("view", None),
                        None,
                        &relation.provenance,
                        "definition",
                        migration_definition,
                        &observed.definition,
                    );
                }
            }
            if columns_reconciled(projected_definition.as_ref(), observed) {
                view.columns.clone_from(&observed.columns);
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
                &observed.comment,
            );
        }
        view.comment.clone_from(&relation.comment);
        view.materialized = relation.kind == SchemaRelationKind::MaterializedView;
        merge_indexes(relation, view, observed_view.as_ref(), &mut context);
    }

    let observed = observed_table.is_some() || observed_view.is_some();
    let mut available = BTreeSet::new();
    if observed {
        available.extend(
            Category::ALL
                .into_iter()
                .filter(|category| relation.coverage.category(*category).is_proven()),
        );
        if observed_view.as_ref().is_some_and(|observed| {
            observed.columns.is_some()
                && columns_reconciled(projected_definition.as_ref(), observed)
        }) {
            available.insert(Category::Columns);
        }
        if sql.as_ref().is_some_and(|view| view.indexes.is_some()) {
            available.insert(Category::Indexes);
        }
    }
    let remove_database_view = observed_view.is_none();
    MergedView {
        sql,
        database_table: observed_table,
        database_view: observed_view,
        remove_database_view,
        available,
        observed,
    }
}

fn columns_reconciled(projected_definition: Option<&String>, observed: &SnapshotView) -> bool {
    projected_definition
        .is_none_or(|definition| definitions_match(definition, &observed.definition))
}

fn definitions_match(migration: &str, observed: &str) -> bool {
    migration == observed
        || canonical_definition(migration)
            .zip(canonical_definition(observed))
            .is_some_and(|(migration, observed)| migration == observed)
}

fn canonical_definition(definition: &str) -> Option<String> {
    let mut statements = crate::parse_postgres_sql(definition).ok()?.into_iter();
    match (statements.next(), statements.next()) {
        (Some(sqlparser::ast::Statement::Query(query)), None) => Some(query.to_string()),
        _ => None,
    }
}

fn merge_indexes(
    relation: &SchemaRelation,
    view: &mut SnapshotView,
    observed: Option<&SnapshotView>,
    context: &mut Comparison<'_>,
) {
    let Some(observed_indexes) = observed.and_then(|observed| observed.indexes.clone()) else {
        view.indexes = proven_indexes(relation);
        return;
    };
    let mut baseline = SnapshotTable::default();
    let candidate = SnapshotTable {
        indexes: observed_indexes,
        ..Default::default()
    };
    indexes::merge(relation, &mut baseline, &candidate, context);
    view.indexes = Some(baseline.indexes);
}

fn proven_indexes(relation: &SchemaRelation) -> Option<BTreeMap<String, SnapshotIndex>> {
    relation.coverage.indexes.is_proven().then(|| {
        relation
            .indexes
            .values()
            .map(|index| {
                let mut converted = crate::catalog::from_state::convert_index(index);
                super::super::coverage::withhold_index_state(&mut converted);
                (pg_quote_ident(&index.name), converted)
            })
            .collect()
    })
}

fn view_kind(relation: &SchemaRelation) -> &'static str {
    if relation.kind == SchemaRelationKind::MaterializedView {
        "materialized view"
    } else {
        "view"
    }
}

fn view_snapshot_kind(view: &SnapshotView) -> &'static str {
    if view.materialized {
        "materialized view"
    } else {
        "view"
    }
}
