use super::{query_schema_complete, Category, Evidence, SchemaState};

pub(super) fn for_queries(state: &SchemaState, schema: Option<&str>) -> Evidence {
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
                    || schema.is_some_and(|schema| {
                        statement
                            .target
                            .as_ref()
                            .is_some_and(|(owner, _)| owner != schema)
                    })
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
            || (category == Category::Partitions
                && relation.kind
                    != no_mistakes_postgres_engine::SchemaRelationKind::PartitionedTable
                && coverage.allows_only_removal())
    }) && state
        .opaque_statements
        .iter()
        .all(|statement| !statement.categories.contains(&category))
}
