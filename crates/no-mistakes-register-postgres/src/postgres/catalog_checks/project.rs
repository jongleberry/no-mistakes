use super::{
    CatalogConflictTreatment, CatalogConflicts, Path, Projection, Reports, Result, SchemaState,
    Scope, SourceStore,
};
use no_mistakes_postgres_engine::catalog::checks::{
    ConflictSeverity, ConflictTreatment, ProjectInput as EngineProjectInput,
};

pub(super) fn observe_catalog(
    connection_env: Option<&str>,
    schema: Option<&str>,
) -> Result<Option<serde_json::Value>> {
    connection_env
        .map(|connection_env| {
            no_mistakes_core::postgres_catalog::generate(
                &no_mistakes_core::postgres_catalog::PostgresCatalogOptions {
                    connection_env: connection_env.into(),
                    schema: schema.unwrap_or("public").into(),
                    coverage: Default::default(),
                    search_path_schemas: vec!["pg_catalog".into()],
                    current_database: None,
                },
            )
        })
        .transpose()
}

pub(super) fn project(
    state: &SchemaState,
    scope: &Scope,
    input: ProjectInput<'_>,
    reports: &mut Reports,
) -> Result<Option<Projection>> {
    let treatment = match input.treatment {
        CatalogConflictTreatment::Skip => ConflictTreatment::Skip,
        CatalogConflictTreatment::Both => ConflictTreatment::Both,
        CatalogConflictTreatment::Sql => ConflictTreatment::Sql,
        CatalogConflictTreatment::Database => ConflictTreatment::Database,
    };
    let severity = match input.severity {
        CatalogConflicts::Warn => ConflictSeverity::Warn,
        CatalogConflicts::Error => ConflictSeverity::Error,
    };
    no_mistakes_postgres_engine::catalog::checks::project(
        state,
        scope,
        EngineProjectInput {
            root: input.root,
            sources: input.sources,
            schema: input.schema,
            live: input.live,
            treatment,
            severity,
            collect_gaps: input.collect_gaps,
        },
        reports,
    )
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
