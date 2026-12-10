use super::*;
mod shape;
use no_mistakes_postgres_engine::catalog::supplement::{
    load_saved_projection, SavedCatalogProjection,
};
use no_mistakes_postgres_engine::SchemaCoverageCategory as Category;
mod standalone;
mod static_evidence;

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
                search_path_schemas: vec!["pg_catalog".into()],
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
    if scope.shape && !state.migration_order.is_empty() {
        return shape::project_shape(state, scope, input, reports);
    }
    let ProjectInput {
        root,
        sources,
        schema,
        live,
        treatment,
        severity,
        collect_gaps,
    } = input;
    if !scope.migrations.is_empty() && state.migration_order.is_empty() {
        if live.is_some() || !scope.path.is_empty() {
            reports.warnings.insert(format!(
                "PostgreSQL sqlInclude matched no migration files: {:?}; the supplement could not be compared with migration evidence",
                scope.migrations
            ));
        } else if scope.shape {
            reports.warnings.insert(format!(
                "PostgreSQL sqlInclude matched no migration files: {:?}",
                scope.migrations
            ));
        }
    }
    let supplement = if let Some(live) = live {
        supplement_from_value(state, schema, live.clone())?
    } else if !scope.path.is_empty() {
        match load_saved_projection(state, schema, root, &scope.path, sources)? {
            SavedCatalogProjection::Standalone(catalog) => {
                return Ok(Some(standalone::project(
                    catalog,
                    state,
                    schema,
                    collect_gaps,
                )));
            }
            SavedCatalogProjection::Supplement(supplement) => *supplement,
        }
    } else {
        if scope.migrations.is_empty() || state.migration_order.is_empty() {
            return Ok(None);
        }
        let evidence = static_evidence::for_queries(state, schema);
        return Ok(Some(Projection {
            source: Arc::new(
                no_mistakes_postgres_engine::catalog::supplement::static_projection(state, schema)?,
            ),
            fallback: static_evidence::scoped_projection(state, schema, evidence)?,
            alternate: None,
            evidence,
            unresolved: if collect_gaps {
                uncertainty::unresolved(state, schema, |_, _, _| {
                    uncertainty::Resolution::Unresolved
                })
            } else {
                Vec::new()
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
        partitions_complete: complete_category(selected, Category::Partitions),
        query_columns_complete: complete_category(selected, Category::Columns),
        query_schema_complete: query_schema_complete(|category| {
            complete_category(selected, category)
        }),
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
                partitions_complete: supplement
                    .has_complete_observed_category(Category::Partitions),
                query_columns_complete: supplement
                    .has_complete_observed_category(Category::Columns),
                query_schema_complete: query_schema_complete(|category| {
                    supplement.has_complete_observed_category(category)
                }),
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
    Ok(Some(Projection {
        source: Arc::new(supplement.project(primary)?),
        fallback,
        alternate,
        evidence: evidence(primary),
        unresolved: if collect_gaps {
            uncertainty::unresolved(state, schema, |target, category, exact| {
                uncertainty::supplement_resolution(&supplement, target, category, exact, |c| {
                    complete_category(primary, c)
                })
            })
        } else {
            Vec::new()
        },
    }))
}

fn query_schema_complete(proven: impl FnMut(Category) -> bool) -> bool {
    use Category::{Columns, Constraints, Indexes, Partitions};
    [Columns, Constraints, Partitions, Indexes]
        .into_iter()
        .all(proven)
}

#[derive(Clone, Copy)]
pub(super) struct ProjectInput<'a> {
    pub(super) root: &'a Path,
    pub(super) sources: &'a SourceStore,
    pub(super) schema: Option<&'a str>,
    pub(super) live: Option<&'a serde_json::Value>,
    pub(super) treatment: CatalogConflictTreatment,
    pub(super) severity: CatalogConflicts,
    pub(super) collect_gaps: bool,
}

impl Projection {
    pub(super) fn bind_runtime_tables(&mut self, patterns: &RuntimeTablePatterns) {
        Arc::make_mut(&mut self.source).bind_runtime_tables(patterns);
        for (catalog, _) in self.fallback.iter_mut().chain(&mut self.alternate) {
            Arc::make_mut(catalog).bind_runtime_tables(patterns);
        }
    }
}
