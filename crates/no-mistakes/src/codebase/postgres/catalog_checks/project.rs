use super::*;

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
        live_schema,
        live,
        treatment,
        severity,
    } = input;
    let supplement = if let Some(live) = live {
        supplement_from_value(state, Some(live_schema), live.clone())?
    } else if !scope.path.is_empty() {
        if state.relations.is_empty() && state.opaque_statements.is_empty() {
            // A query-only SQL scope contributes no migration evidence.
            return Ok(Some(Projection {
                source: Arc::new(SchemaCatalog::load(root, &scope.path, sources)?),
                alternate: None,
                evidence: Evidence {
                    columns_complete: false,
                    database_indexes_complete: true,
                },
            }));
        }
        supplement_from_file(state, schema, root, &scope.path, sources)?
    } else {
        if scope.migrations.is_empty() || state.migration_order.is_empty() {
            return Ok(None);
        }
        return Ok(Some(Projection {
            source: Arc::new(
                no_mistakes_postgres_engine::catalog::supplement::static_projection(state, schema)?,
            ),
            alternate: None,
            evidence: Evidence {
                columns_complete: state
                    .relations
                    .values()
                    .all(|relation| relation.coverage.columns.is_proven()),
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
    let alternate = (treatment == CatalogConflictTreatment::Both
        && !supplement.conflicts.is_empty())
    .then(|| supplement.project(CatalogTreatment::Database).map(Arc::new))
    .transpose()?;
    Ok(Some(Projection {
        source: Arc::new(supplement.project(primary)?),
        alternate,
        evidence: Evidence {
            columns_complete: supplement.has_complete_category(
                no_mistakes_postgres_engine::SchemaCoverageCategory::Columns,
            ),
            database_indexes_complete: supplement.has_complete_database_index_state(),
        },
    }))
}

#[derive(Clone, Copy)]
pub(super) struct ProjectInput<'a> {
    pub(super) root: &'a Path,
    pub(super) sources: &'a SourceStore,
    pub(super) schema: Option<&'a str>,
    pub(super) live_schema: &'a str,
    pub(super) live: Option<&'a serde_json::Value>,
    pub(super) treatment: CatalogConflictTreatment,
    pub(super) severity: CatalogConflicts,
}
