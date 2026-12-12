use super::{uncertainty, Evidence, Projection};
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog, SchemaState};
use std::sync::Arc;

pub(super) fn project(
    catalog: Box<SchemaCatalog>,
    state: &SchemaState,
    schema: Option<&str>,
    collect_gaps: bool,
) -> Projection {
    let complete = catalog.coverage() == CatalogCoverage::Complete;
    let unresolved = if collect_gaps {
        uncertainty::unresolved_in(
            state,
            schema,
            catalog.current_database(),
            |target, category, _| {
                catalog
                    .resolves_replay_category_replay_aware(state, target, category)
                    .into()
            },
        )
    } else {
        Vec::new()
    };
    Projection {
        source: Arc::from(catalog),
        fallback: None,
        alternate: None,
        evidence: Evidence {
            columns_complete: complete,
            partitions_complete: complete,
            query_columns_complete: complete,
            query_schema_complete: complete,
            supplemental_keys_complete: complete,
            database_indexes_complete: true,
        },
        unresolved,
    }
}
