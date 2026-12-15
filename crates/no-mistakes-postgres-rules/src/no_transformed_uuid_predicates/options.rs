use super::RULE_ID;
use anyhow::Result;
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, PostgresSchemaOptions};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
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
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub unanalyzable_sql: String,
    pub schema_catalog_path: String,
    pub check_transformed_joins: bool,
}

pub struct CompiledOptions {
    pub include: GlobMatcher,
    pub exclude: GlobMatcher,
    pub schema: PostgresSchemaOptions,
    pub embedded: EmbeddedSqlOptions,
    pub schema_catalog_path: String,
    pub check_transformed_joins: bool,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    GlobMatcher::new(&opts.sql_include, &format!("{RULE_ID} sqlInclude"))?;
    Ok(CompiledOptions {
        include: GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?,
        exclude: GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?,
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_trusted_sql_tags(&opts.trusted_sql_tags),
        schema_catalog_path: opts.schema_catalog_path.clone(),
        check_transformed_joins: opts.check_transformed_joins,
        fail_unanalyzable: no_mistakes_postgres_engine::rule_options::fail_unanalyzable_sql(
            RULE_ID,
            &opts.unanalyzable_sql,
        )?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
    })
}

#[cfg(test)]
mod tests;
