use super::RULE_ID;
use anyhow::Result;
use no_mistakes_postgres_engine::{rule_options::fail_unanalyzable_sql, EmbeddedSqlOptions};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sql_include: Vec<String>,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    #[serde(default)]
    pub executor_syntax: no_mistakes_postgres_engine::options::ExecutorSyntax,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<no_mistakes_postgres_engine::TrustedSqlTag>,
    pub unanalyzable_sql: String,
}

pub struct CompiledOptions {
    pub include: GlobMatcher,
    pub exclude: GlobMatcher,
    pub schema: no_mistakes_postgres_engine::PostgresSchemaOptions,
    pub embedded: EmbeddedSqlOptions,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
}

impl CompiledOptions {
    pub fn includes(
        &self,
        rel: &str,
        sql: bool,
        supports_non_ts_sql: impl FnOnce(&Path, &EmbeddedSqlOptions) -> bool,
    ) -> bool {
        let excluded = !self.exclude.is_empty() && self.exclude.is_match(rel);
        if excluded {
            return false;
        }
        if rel.ends_with(".sql") {
            return sql;
        }
        (no_mistakes_ts_facts::extract::is_indexable(Path::new(rel))
            || supports_non_ts_sql(Path::new(rel), &self.embedded))
            && (self.include.is_empty() || self.include.is_match(rel))
    }
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let include = GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))?;
    let exclude = GlobMatcher::new(&opts.exclude, &format!("{RULE_ID} exclude"))?;
    GlobMatcher::new(&opts.sql_include, &format!("{RULE_ID} sqlInclude"))?;
    Ok(CompiledOptions {
        include,
        exclude,
        schema: no_mistakes_postgres_engine::PostgresSchemaOptions {
            sql_include: opts.sql_include.clone(),
        },
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_executor_syntax(&opts.executor_syntax)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_trusted_sql_tags(&opts.trusted_sql_tags),
        fail_unanalyzable: fail_unanalyzable_sql(RULE_ID, &opts.unanalyzable_sql)?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
    })
}

#[cfg(test)]
mod tests;
