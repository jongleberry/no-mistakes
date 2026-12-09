use super::*;
use no_mistakes_postgres_engine::catalog::supplement::{
    migration_shape_projection, supplement_from_file,
};

pub(super) fn project_shape(
    state: &SchemaState,
    scope: &Scope,
    input: ProjectInput<'_>,
    reports: &mut Reports,
) -> Result<Option<Projection>> {
    if state.migration_order.is_empty() {
        reports.warnings.insert(format!(
            "PostgreSQL sqlInclude matched no migration files: {:?}",
            scope.migrations
        ));
        return Ok(None);
    }
    let supplement = if let Some(live) = input.live {
        Some(supplement_from_value(state, input.schema, live.clone())?)
    } else if scope.path.is_empty() {
        None
    } else {
        match supplement_from_file(state, input.schema, input.root, &scope.path, input.sources) {
            Ok(supplement) => Some(supplement),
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
        reports.conflicts(&supplement.conflicts, input.severity);
    }
    let catalog = migration_shape_projection(state, input.schema, supplement.as_ref())?;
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
    }))
}
