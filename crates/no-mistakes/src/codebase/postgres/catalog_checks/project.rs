use super::*;
use no_mistakes_postgres_engine::catalog::supplement::{
    load_saved_projection, replay_gaps_in_scope, SavedCatalogProjection,
};
use no_mistakes_postgres_engine::SchemaCoverageCategory as Category;

pub(super) fn observe_catalog(
    connection_env: Option<&str>,
    schema: Option<&str>,
) -> Result<Option<serde_json::Value>> {
    connection_env
        .map(|connection_env| {
            crate::postgres_catalog::generate(&crate::postgres_catalog::PostgresCatalogOptions {
                connection_env: connection_env.into(),
                schema: schema.unwrap_or("public").into(),
                coverage: Default::default(),
                search_path_schemas: Vec::new(),
                current_database: None,
            })
        })
        .transpose()
}

pub(super) fn project(
    state: &SchemaState,
    scope: &Scope,
    input: ProjectInput<'_>,
    reports: &mut Reports,
) -> Result<Option<Projection>> {
    let ProjectInput {
        root,
        sources,
        schema,
        live,
        treatment,
        severity,
    } = input;
    if !scope.migrations.is_empty()
        && state.migration_order.is_empty()
        && (live.is_some() || !scope.path.is_empty())
    {
        reports.warnings.insert(format!(
            "PostgreSQL sqlInclude matched no migration files: {:?}; the supplement could not be compared with migration evidence",
            scope.migrations
        ));
    }
    let supplement = if let Some(live) = live {
        supplement_from_value(state, schema, live.clone())?
    } else if !scope.path.is_empty() {
        match load_saved_projection(state, schema, root, &scope.path, sources)? {
            SavedCatalogProjection::Standalone(catalog) => {
                let complete =
                    catalog.coverage() == no_mistakes_postgres_engine::CatalogCoverage::Complete;
                return Ok(Some(Projection {
                    source: Arc::from(catalog),
                    unresolved_schema_gaps: Vec::new(),
                    fallback: None,
                    alternate: None,
                    evidence: Evidence {
                        columns_complete: complete,
                        constraints_complete: complete,
                        partitions_complete: complete,
                        supplemental_keys_complete: complete,
                        database_indexes_complete: true,
                    },
                }));
            }
            SavedCatalogProjection::Supplement(supplement) => *supplement,
        }
    } else {
        if scope.migrations.is_empty() || state.migration_order.is_empty() {
            return Ok(None);
        }
        return Ok(Some(Projection {
            source: Arc::new(
                no_mistakes_postgres_engine::catalog::supplement::static_projection(state, schema)?,
            ),
            unresolved_schema_gaps: replay_gaps_in_scope(state, schema),
            fallback: None,
            alternate: None,
            evidence: Evidence {
                columns_complete: static_category_complete(state, schema, Category::Columns),
                constraints_complete: static_category_complete(
                    state,
                    schema,
                    Category::Constraints,
                ),
                partitions_complete: static_category_complete(state, schema, Category::Partitions),
                supplemental_keys_complete: false,
                database_indexes_complete: false,
            },
        }));
    };
    reports.conflicts(&supplement.conflicts, severity);
    let primary = match treatment {
        CatalogConflictTreatment::Sql | CatalogConflictTreatment::Both => CatalogTreatment::Sql,
        CatalogConflictTreatment::Database => CatalogTreatment::Database,
        CatalogConflictTreatment::Skip => CatalogTreatment::Skip,
    };
    let complete_category = |selected, category| match selected {
        CatalogTreatment::Database => supplement.has_complete_database_category(category),
        CatalogTreatment::Sql => supplement.has_complete_category(category),
        CatalogTreatment::Skip => supplement.has_complete_skip_category(category),
    };
    let evidence = |selected| Evidence {
        columns_complete: complete_category(selected, Category::Columns),
        constraints_complete: complete_category(selected, Category::Constraints),
        partitions_complete: complete_category(selected, Category::Partitions),
        supplemental_keys_complete: [Category::Columns, Category::Constraints, Category::Indexes]
            .into_iter()
            .all(|category| complete_category(selected, category)),
        database_indexes_complete: match selected {
            CatalogTreatment::Database => supplement.has_complete_database_projection_index_state(),
            CatalogTreatment::Sql => supplement.has_complete_database_index_state(),
            CatalogTreatment::Skip => supplement.has_complete_skip_index_state(),
        },
    };
    let fallback = matches!(
        treatment,
        CatalogConflictTreatment::Sql | CatalogConflictTreatment::Both
    )
    .then(|| supplement.project_observed())
    .flatten()
    .transpose()?
    .map(|catalog| {
        (
            Arc::new(catalog),
            Evidence {
                columns_complete: supplement.has_complete_observed_category(Category::Columns),
                constraints_complete: supplement
                    .has_complete_observed_category(Category::Constraints),
                partitions_complete: supplement
                    .has_complete_observed_category(Category::Partitions),
                supplemental_keys_complete: [
                    Category::Columns,
                    Category::Constraints,
                    Category::Indexes,
                ]
                .into_iter()
                .all(|category| supplement.has_complete_observed_category(category)),
                database_indexes_complete: supplement.has_complete_observed_index_state(),
            },
        )
    });
    let alternate = (treatment == CatalogConflictTreatment::Both
        && !supplement.conflicts.is_empty())
    .then(|| {
        let catalog = supplement.project(CatalogTreatment::Database)?;
        Ok::<_, anyhow::Error>((Arc::new(catalog), evidence(CatalogTreatment::Database)))
    })
    .transpose()?;
    let unresolved_schema_gaps = if treatment == CatalogConflictTreatment::Database {
        Vec::new()
    } else {
        replay_gaps_in_scope(state, supplement.replay_schema())
            .into_iter()
            .filter_map(|statement| supplement.unresolved_statement(&statement))
            .collect()
    };
    Ok(Some(Projection {
        source: Arc::new(supplement.project(primary)?),
        unresolved_schema_gaps,
        fallback,
        alternate,
        evidence: evidence(primary),
    }))
}

fn static_category_complete(state: &SchemaState, schema: Option<&str>, category: Category) -> bool {
    state
        .relations
        .iter()
        .filter(|((relation_schema, _), _)| {
            schema.is_none_or(|selected| relation_schema == selected)
        })
        .all(|(_, relation)| relation.coverage.category(category).is_proven())
        && state
            .opaque_statements
            .iter()
            .filter(|statement| statement.in_schema_scope(schema))
            .all(|statement| !statement.categories.contains(&category))
}

#[derive(Clone, Copy)]
pub(super) struct ProjectInput<'a> {
    pub(super) root: &'a Path,
    pub(super) sources: &'a SourceStore,
    pub(super) schema: Option<&'a str>,
    pub(super) live: Option<&'a serde_json::Value>,
    pub(super) treatment: CatalogConflictTreatment,
    pub(super) severity: CatalogConflicts,
}
