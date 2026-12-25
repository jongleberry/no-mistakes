use super::{Options, Policy, RULE_ID};
use anyhow::Result;
use no_mistakes_postgres_engine::EmbeddedSqlOptions;
use no_mistakes_postgres_engine::PostgresSchemaOptions;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;

pub struct CompiledOptions {
    pub schema_catalog_path: Option<String>,
    pub schema_catalog_inherited: bool,
    include: GlobMatcher,
    exclude: GlobMatcher,
    pub schema: PostgresSchemaOptions,
    pub embedded: EmbeddedSqlOptions,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
    pub policy: Policy,
    /// The configured `postgresCatalog.schema`, which the caller supplies.
    pub declared_schema: Option<String>,
}

impl CompiledOptions {
    pub fn includes(&self, rel: &str) -> bool {
        (self.include.is_empty() || self.include.is_match(rel))
            && (self.exclude.is_empty() || !self.exclude.is_match(rel))
    }
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let schema_catalog_inherited = opts.sql_include_locked;
    let schema_catalog_path = match &opts.schema_catalog_path {
        None => None,
        Some(raw) => {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                if schema_catalog_inherited {
                    None
                } else {
                    anyhow::bail!("{RULE_ID} option schemaCatalogPath: must not be empty");
                }
            } else {
                match no_mistakes_postgres_engine::catalog::normalize_catalog_path(trimmed) {
                    Ok(_) => Some(trimmed.to_string()),
                    Err(_) if schema_catalog_inherited => None,
                    Err(error) => return Err(error),
                }
            }
        }
    };
    let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
    let exclude = GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?;
    Ok(CompiledOptions {
        declared_schema: None,
        schema_catalog_path,
        schema_catalog_inherited,
        include,
        exclude,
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
        fail_unanalyzable: no_mistakes_postgres_engine::rule_options::fail_unanalyzable_sql(
            RULE_ID,
            &opts.unanalyzable_sql,
        )?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
        policy: Policy::from(opts),
    })
}

#[cfg(test)]
mod tests;
