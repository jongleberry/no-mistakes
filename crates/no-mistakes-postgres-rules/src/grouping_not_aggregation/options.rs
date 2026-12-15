use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, PostgresSchemaOptions, TrustedSqlTag};
use no_mistakes_postgres_sql::sql_include_policy::effective_sql_include;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;

pub const RULE_ID: &str = "postgres-grouping-not-aggregation";

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct RuleOptions {
    pub schema_catalog_path: String,
    pub unanalyzable_sql: String,
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sql_include: Vec<String>,
    pub sql_include_locked: bool,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub executor_option_properties: Vec<String>,
    pub trusted_sql_tags: Vec<TrustedSqlTag>,
    pub sql_literal_helpers: Vec<String>,
}

pub struct CompiledOptions {
    pub schema_catalog_path: String,
    pub include: GlobMatcher,
    pub exclude: GlobMatcher,
    pub schema: PostgresSchemaOptions,
    pub embedded: EmbeddedSqlOptions,
}

pub fn compile_options(opts: &RuleOptions) -> Result<CompiledOptions> {
    validate_unanalyzable_sql(&opts.unanalyzable_sql)?;
    GlobMatcher::new(&opts.sql_include, &format!("{RULE_ID} sqlInclude"))?;
    Ok(CompiledOptions {
        schema_catalog_path: opts.schema_catalog_path.clone(),
        include: GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?,
        exclude: GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?,
        schema: PostgresSchemaOptions {
            sql_include: effective_sql_include(&opts.sql_include, opts.sql_include_locked),
        },
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_executor_option_properties(&opts.executor_option_properties)
            .with_trusted_sql_tags(&opts.trusted_sql_tags)
            .with_sql_literal_helpers(&opts.sql_literal_helpers),
    })
}

fn validate_unanalyzable_sql(value: &str) -> Result<()> {
    let trimmed = value.trim();
    if trimmed.is_empty()
        || trimmed.eq_ignore_ascii_case("fail")
        || trimmed.eq_ignore_ascii_case("ignore")
        || trimmed.eq_ignore_ascii_case("advise")
        || trimmed.eq_ignore_ascii_case("report")
    {
        return Ok(());
    }
    bail!("{RULE_ID}: unanalyzableSql must be `fail`, `ignore`, or `advise`, got `{trimmed}`")
}

impl CompiledOptions {
    pub fn includes(&self, rel: &str, sql: bool, indexable: bool) -> bool {
        (self.exclude.is_empty() || !self.exclude.is_match(rel))
            && if rel.ends_with(".sql") {
                sql
            } else {
                indexable && (self.include.is_empty() || self.include.is_match(rel))
            }
    }
}

#[cfg(test)]
mod tests;
