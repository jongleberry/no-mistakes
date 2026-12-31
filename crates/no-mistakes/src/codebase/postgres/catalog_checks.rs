use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::schema::{CatalogConflictTreatment, CatalogConflicts, RuleDef};
use anyhow::Result;
use no_mistakes_postgres_engine::catalog::RuntimeTablePatterns;
use no_mistakes_postgres_engine::{CatalogCoverage, SchemaCatalog, SchemaState};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

mod bind;
mod cache;
mod django;
mod findings;
mod gaps;
mod project;
mod replay;
mod report;
use cache::Projections;
use project::ProjectInput;
mod scope;
mod state;
mod types;
mod uncertainty;
use report::Reports;
pub(crate) use scope::is_shape_rule;
use scope::{applications, projection_scope, RuleInput};
pub use scope::{configure_catalog_supplement_plan, has_migration_scope};
use types::{Catalogs, Evidence, Projection, Scope};

mod inputs;
pub use inputs::{CatalogCheckInputs, CatalogCheckProjection, CatalogCheckRequest};

pub fn catalog_checks(input: CatalogCheckInputs<'_>) -> Result<Option<CatalogCheckProjection>> {
    let root = input.root;
    let config = input.config;

    let sources = input.sources;
    let request = &input.request;
    let runtime_tables = RuntimeTablePatterns::compile(&config.postgres_catalog.runtime_tables)?;
    let reader = django::Reader::new(&input)?;
    if request.asks_for_nothing(config) {
        return Ok(None);
    }
    let reports = report::new_reports(&config.postgres_catalog.allow)?;
    let severity = request
        .conflicts
        .unwrap_or(config.postgres_catalog.conflicts);
    let treatment = request
        .treatment
        .unwrap_or(config.postgres_catalog.conflict_treatment);
    let schema = config.postgres_catalog.schema.as_deref();
    let collect_gaps = applications(config).try_fold(false, |found, (_, rule)| {
        Ok::<_, anyhow::Error>(found || config.strict_schema_analysis(rule)?)
    })?;
    let live = project::observe_catalog(request.connection_env, schema)?;
    let project_input = ProjectInput {
        root,
        sources,
        schema,
        live: live.as_ref(),
        treatment,
        severity,
        collect_gaps,
    };
    rules::project_rules(input, project_input, reader, runtime_tables, reports)
}
mod rules;
fn bind_catalog(rule: &mut RuleDef, key: &str) {
    debug_assert!(!key.is_empty());
    rule.options["schemaCatalogPath"] = key.into();
}

fn unbind_catalog(rule: &mut RuleDef) {
    rule.options.remove("schemaCatalogPath");
}

#[cfg(test)]
mod fixture_tests;
