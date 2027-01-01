//! Required predicates for prepared PostgreSQL statements and catalogs.
use anyhow::Result;
use no_mistakes_postgres_engine::{AllowEntry, EmbeddedSqlOptions};
use no_mistakes_rule_kernel::config_entries::ConfigEntries;
use serde::Deserialize;
#[cfg(test)]
#[macro_use]
mod tests;
mod matches;
pub use matches::RequiredMatch;
mod scan;
pub use scan::{evaluate_matches, MatchBatch, MatchReport};
mod validate;
pub use scan::{
    catalog_findings, needs_partition_facts, sql_finding, statement_findings, Finding, Obligations,
};
pub const RULE_ID: &str = "postgres-required-predicates";

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct RelationOption {
    pub table: String,
    pub require: Vec<String>,
    pub require_columns: Vec<String>,
}

struct RequiredColumn {
    configured: String,
    name: String,
}

struct CompiledRelation {
    table: String,
    require: Vec<String>,
    require_columns: Vec<RequiredColumn>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct PartitionExemption {
    pub table: String,
    pub reason: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sql_include: Vec<String>,
    #[serde(default)]
    pub sql_include_locked: bool,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub executor_option_properties: Option<Vec<String>>,
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub relations: Vec<RelationOption>,
    pub require_matches: Option<Vec<RequiredMatch>>,
    pub unanalyzable_sql: String,
    pub schema_catalog_path: String,
    pub partition_keys: String,
    pub partition_key_exemptions: Vec<PartitionExemption>,
    pub allow: Vec<AllowEntry>,
}

pub struct CompiledOptions {
    pub embedded: EmbeddedSqlOptions,
    relations: Vec<CompiledRelation>,
    require_matches: Vec<RequiredMatch>,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
    pub schema_catalog_path: Option<String>,
    pub partition_keys: bool,
    partition_key_exemptions: Vec<PartitionExemption>,
    allow: Vec<AllowEntry>,
    config: ConfigEntries,
}

impl CompiledOptions {
    /// Report stale entries at their lines in the config.
    pub fn with_config_entries(mut self, config: ConfigEntries) -> Self {
        self.config = config;
        self
    }

    pub fn is_empty(&self) -> bool {
        self.require_matches.is_empty() && self.relations.is_empty() && !self.partition_keys
    }
}

/// Keep scope validation between partition checks and column compilation.
pub fn compile_with_scope<S>(
    opts: &Options,
    scope: impl FnOnce() -> Result<S>,
) -> Result<(S, CompiledOptions)> {
    validate::check(opts)?;
    let require_matches = matches::compile(opts.require_matches.as_deref())?;
    let scope = scope()?;
    let partition_keys = opts.partition_keys == "require";
    let compiled = CompiledOptions {
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_trusted_sql_tags(&opts.trusted_sql_tags),
        require_matches,
        relations: validate::compile_relations(&opts.relations)?,
        fail_unanalyzable: no_mistakes_postgres_engine::rule_options::fail_unanalyzable_sql(
            RULE_ID,
            &opts.unanalyzable_sql,
        )?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
        schema_catalog_path: (!opts.schema_catalog_path.trim().is_empty())
            .then(|| opts.schema_catalog_path.clone()),
        partition_keys,
        partition_key_exemptions: opts.partition_key_exemptions.clone(),
        allow: opts.allow.clone(),
        config: ConfigEntries::default(),
    };
    Ok((scope, compiled))
}
