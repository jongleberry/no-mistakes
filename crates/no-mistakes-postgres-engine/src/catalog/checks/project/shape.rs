use super::{
    supplement_from_value, uncertainty, Arc, CatalogTreatment, Category, ConflictTreatment,
    Evidence, ProjectInput, Projection, Reports, Result, SchemaState, Scope,
};
use crate::catalog::supplement::{
    load_saved_shape_evidence, migration_shape_projection, ordering_shape_projection,
    OrderingEvidence, SavedShapeEvidence,
};

pub(super) fn project_shape(
    state: &SchemaState,
    scope: &Scope,
    input: ProjectInput<'_>,
    reports: &mut Reports,
) -> Result<Option<Projection>> {
    let mut ordering: Option<Box<OrderingEvidence>> = None;
    let supplement = if let Some(live) = input.live {
        Some(supplement_from_value(state, input.schema, live.clone())?)
    } else if scope.path.is_empty() {
        None
    } else {
        match load_saved_shape_evidence(state, input.schema, input.root, &scope.path, input.sources)
        {
            Ok(SavedShapeEvidence::Supplement(supplement)) => Some(*supplement),
            Ok(SavedShapeEvidence::Ordering(evidence)) => {
                ordering = Some(evidence);
                None
            }
            Err(error) => {
                reports.warnings.insert(format!(
                    "Could not use PostgreSQL schema supplement {}: {error}",
                    scope.path
                ));
                None
            }
        }
    };
    if let Some(supplement) = &supplement {
        reports.record_conflicts(
            &supplement.conflicts,
            input.severity,
            input.treatment != ConflictTreatment::Sql,
        );
    }
    let catalog = match &ordering {
        Some(evidence) => ordering_shape_projection(state, input.schema, evidence)?,
        None => migration_shape_projection(state, input.schema, supplement.as_ref())?,
    };
    let unresolved = if input.collect_gaps {
        match (&supplement, &ordering) {
            (_, Some(_)) => uncertainty::unresolved(state, input.schema, |target, category, _| {
                let Some(target) = target else {
                    return uncertainty::Resolution::Unresolved;
                };
                if !catalog.shape_replay_category_known(target, category) {
                    return uncertainty::Resolution::Unresolved;
                }
                if category == Category::Columns && catalog.shape_ordering_columns_for(target) {
                    uncertainty::Resolution::OrderingPartial
                } else {
                    uncertainty::Resolution::Full
                }
            }),
            (Some(supplement), None) => {
                let primary = match input.treatment {
                    ConflictTreatment::Sql | ConflictTreatment::Both => CatalogTreatment::Sql,
                    ConflictTreatment::Database => CatalogTreatment::Database,
                    ConflictTreatment::Skip => CatalogTreatment::Skip,
                };
                uncertainty::unresolved_in(
                    state,
                    input.schema,
                    supplement.current_database(),
                    |target, category, exact| {
                        uncertainty::supplement_resolution(
                            supplement,
                            target,
                            category,
                            exact,
                            |c| match primary {
                                CatalogTreatment::Database => {
                                    supplement.has_complete_database_category(c)
                                }
                                CatalogTreatment::Sql => supplement.has_complete_category(c),
                                CatalogTreatment::Skip => supplement.has_complete_skip_category(c),
                            },
                        )
                    },
                )
            }
            (None, None) => uncertainty::unresolved(state, input.schema, |_, _, _| {
                uncertainty::Resolution::Unresolved
            }),
        }
    } else {
        Vec::new()
    };
    Ok(Some(Projection {
        evidence: Evidence {
            columns_complete: catalog.shape_inventory_complete(Category::Columns),
            partitions_complete: catalog.shape_inventory_complete(Category::Partitions),
            query_columns_complete: false,
            query_schema_complete: false,
            supplemental_keys_complete: false,
            database_indexes_complete: false,
        },
        source: Arc::new(catalog),
        fallback: None,
        alternate: None,
        unresolved,
    }))
}
