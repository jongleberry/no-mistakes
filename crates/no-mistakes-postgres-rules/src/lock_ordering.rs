//! Lock ordering checks over prepared embedded SQL and catalog facts.
mod catalog_check;
pub mod directive;
mod scan;
pub mod verdicts;
use anyhow::Result;
use no_mistakes_postgres_engine::{rule_options::fail_unanalyzable_sql, EmbeddedSqlOptions};
pub use scan::{
    evaluate_versions, findings_for_prepared_call, prepared_findings, UNPARSEABLE_TARGET,
};
use serde::Deserialize;
#[cfg(test)]
mod tests;
pub const RULE_ID: &str = "postgres-lock-ordering";

use directive::DEFAULT_SAFE_DIRECTIVE;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub safe_directive: String,
    pub schema_catalog_path: String,
    pub unanalyzable_sql: String,
}

pub struct CompiledOptions {
    pub embedded: EmbeddedSqlOptions,
    pub safe_directive: String,
    pub schema_catalog_path: Option<String>,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_trusted_sql_tags(&opts.trusted_sql_tags),
        safe_directive: if opts.safe_directive.is_empty() {
            DEFAULT_SAFE_DIRECTIVE.to_string()
        } else {
            opts.safe_directive.clone()
        },
        schema_catalog_path: (!opts.schema_catalog_path.is_empty())
            .then(|| opts.schema_catalog_path.clone()),
        fail_unanalyzable: fail_unanalyzable_sql(RULE_ID, &opts.unanalyzable_sql)?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
    })
}
