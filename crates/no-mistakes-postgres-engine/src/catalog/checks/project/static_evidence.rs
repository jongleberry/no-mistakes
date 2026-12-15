use super::{Category, Evidence, SchemaState};
use crate::catalog::supplement::static_query_projection;
use crate::{SchemaCatalog, SchemaRelationKind};
use no_mistakes_postgres_sql::CategoryCoverage;
use std::collections::BTreeSet;
use std::sync::Arc;

pub fn for_queries(state: &SchemaState, schema: Option<&str>) -> Evidence {
    let query_category_proven = |category| {
        state
            .relations
            .values()
            .filter(|relation| {
                !relation.temporary && schema.is_none_or(|schema| relation.schema == schema)
            })
            .all(|relation| {
                // Query consumers infer view output columns from the replayed definition.
                if category == Category::Columns
                    && relation
                        .view
                        .as_ref()
                        .is_some_and(|view| view.has_proven_definition())
                {
                    return true;
                }
                relation.coverage.category(category).is_proven()
            })
            && state.opaque_statements.iter().all(|statement| {
                !statement.categories.contains(&category)
                    || statement
                        .target
                        .as_ref()
                        .is_some_and(|(owner, _)| !matches_scope(owner, schema))
            })
    };
    Evidence {
        columns_complete: static_category_complete(state, Category::Columns),
        partitions_complete: static_category_complete(state, Category::Partitions),
        query_columns_complete: query_category_proven(Category::Columns),
        query_schema_complete: query_schema_complete(query_category_proven),
        supplemental_keys_complete: false,
        database_indexes_complete: false,
    }
}

fn static_category_complete(state: &SchemaState, category: Category) -> bool {
    state.relations.values().all(|relation| {
        let coverage = relation.coverage.category(category);
        // Losing a leaf edge can withhold the exemption while leaving all keys known.
        coverage.is_proven()
            || (category == Category::Partitions && coverage.has_proven_partition_links())
            || (category == Category::Partitions
                && relation.kind != SchemaRelationKind::PartitionedTable
                && coverage.allows_only_removal())
    }) && state
        .opaque_statements
        .iter()
        .all(|statement| statement.query_catalog_only || !statement.categories.contains(&category))
}

/// Check unaffected relations when replay can identify every relevant gap.
pub fn scoped_projection(
    state: &SchemaState,
    schema: Option<&str>,
    evidence: Evidence,
) -> anyhow::Result<Option<(Arc<SchemaCatalog>, Evidence)>> {
    if evidence.query_schema_complete {
        return Ok(None);
    }
    let mut skipped = BTreeSet::new();
    let mut local_gaps = BTreeSet::new();
    for gap in &state.opaque_statements {
        let Some(target) = &gap.target else {
            if gap.categories.iter().any(|cat| query_category(*cat)) {
                return Ok(None);
            }
            continue;
        };
        for cat in gap
            .categories
            .iter()
            .copied()
            .filter(|cat| query_category(*cat))
        {
            if let Some(step) = gap.replay_step {
                local_gaps.insert((step, cat));
            }
            if matches_scope(&target.0, schema) {
                skipped.insert(target.clone());
            }
        }
    }
    for (key, relation) in &state.relations {
        if relation.temporary || !matches_scope(&key.0, schema) {
            continue;
        }
        for cat in Category::ALL.into_iter().filter(|cat| query_category(*cat)) {
            let CategoryCoverage::Unknown { replay_step, .. } = relation.coverage.category(cat)
            else {
                continue;
            };
            if cat == Category::Columns {
                if let Some(view) = &relation.view {
                    // The binding survives even when its output cannot be projected.
                    if !view.has_proven_definition() {
                        skipped.insert(key.clone());
                    }
                    continue;
                }
            }
            if !replay_step.is_some_and(|step| local_gaps.contains(&(step, cat))) {
                return Ok(None);
            }
            skipped.insert(key.clone());
        }
    }
    if skipped.is_empty() {
        return Ok(None);
    }
    let catalog = static_query_projection(state, schema, skipped)?;
    Ok(Some((
        Arc::new(catalog),
        Evidence {
            query_columns_complete: true,
            query_schema_complete: true,
            ..evidence
        },
    )))
}

fn matches_scope(owner: &str, schema: Option<&str>) -> bool {
    owner != "pg_temp" && schema.is_none_or(|schema| schema == owner)
}

fn query_category(category: Category) -> bool {
    matches!(
        category,
        Category::Columns | Category::Constraints | Category::Partitions | Category::Indexes
    )
}

pub(super) fn query_schema_complete(proven: impl FnMut(Category) -> bool) -> bool {
    use Category::{Columns, Constraints, Indexes, Partitions};
    [Columns, Constraints, Partitions, Indexes]
        .into_iter()
        .all(proven)
}
