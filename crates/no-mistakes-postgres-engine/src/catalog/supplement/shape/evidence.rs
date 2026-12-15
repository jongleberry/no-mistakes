use super::{coverage, CatalogSupplement};
use crate::catalog::names::split_key;
use crate::catalog::snapshot::Snapshot;
use crate::catalog::supplement::shape_saved::OrderingEvidence;
use crate::catalog::CatalogObjectRef;
use no_mistakes_postgres_sql::{
    SchemaCoverageCategory as Category, SchemaProvenance, SchemaRelationKind, SchemaState,
};
use std::collections::{BTreeMap, BTreeSet};

/// Categories whose evidence the projection cannot complete: opaque statements
/// nothing resolves, or replay relations still carrying unknown coverage.
pub(super) fn incomplete_categories(
    state: &SchemaState,
    schema: Option<&str>,
    supplement: Option<&CatalogSupplement>,
    ordering: Option<&OrderingEvidence>,
    resolved: &BTreeMap<(String, String), BTreeSet<Category>>,
    supplemental_views: &BTreeMap<(String, String), (CatalogObjectRef, SchemaProvenance)>,
) -> BTreeSet<Category> {
    Category::ALL
        .into_iter()
        .filter(|category| {
            state.opaque_statements.iter().any(|statement| {
                coverage::opaque_in_scope(state, statement, schema)
                    && statement.view_kind.is_none()
                    && statement.categories.contains(category)
                    && !(statement.query_catalog_only
                        && statement
                            .target
                            .as_ref()
                            .is_some_and(|key| supplemental_views.contains_key(key)))
                    && !supplement.is_some_and(|input| input.resolves_statement(statement))
                    && !ordering.is_some_and(|evidence| {
                        evidence
                            .catalog()
                            .resolves_replay_category(statement.target.as_ref(), *category)
                    })
            }) || state.relations.iter().any(|(key, relation)| {
                !relation.temporary
                    && matches!(
                        relation.kind,
                        SchemaRelationKind::Table | SchemaRelationKind::PartitionedTable
                    )
                    && schema.is_none_or(|scope| scope == key.0)
                    && !relation.coverage.category(*category).is_proven()
                    && !resolved.get(key).is_some_and(|set| set.contains(category))
            })
        })
        .collect::<BTreeSet<_>>()
}

/// Tables the catalog supplement carries that replay cannot account for: they
/// surface in the projection with their provenance so findings locate to the
/// opaque statement that hid them.
pub(super) fn collect_supplemental_tables(
    shape: &mut Snapshot,
    state: &SchemaState,
    supplement: Option<&CatalogSupplement>,
    schema: Option<&str>,
) -> BTreeMap<String, (SchemaProvenance, bool)> {
    let mut supplemental_tables = BTreeMap::new();
    if let Some(input) = supplement {
        for (name, table) in &input.sql.tables {
            let (owner, bare) = split_key(name);
            let key = (
                owner
                    .or_else(|| schema.map(str::to_owned))
                    .unwrap_or_else(|| "public".into()),
                bare,
            );
            if state.relations.contains_key(&key) || state.dropped_tables.contains_key(&key) {
                continue;
            }
            let unknown = state.opaque_statements.iter().find(|statement| {
                statement
                    .target
                    .as_ref()
                    .is_none_or(|target| *target == key)
                    && statement.categories.len() == Category::ALL.len()
            });
            if let Some(statement) = unknown {
                shape.tables.insert(name.clone(), table.clone());
                supplemental_tables.insert(
                    name.clone(),
                    (
                        SchemaProvenance::new(&statement.file, statement.line),
                        table.columns.is_some(),
                    ),
                );
            }
        }
    }
    supplemental_tables
}
