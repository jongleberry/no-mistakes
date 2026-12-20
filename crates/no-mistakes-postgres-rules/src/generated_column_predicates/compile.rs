use super::{validate, CompiledOptions, Options, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, PostgresSchemaOptions};

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let functions = match &opts.functions {
        None => vec!["uuid_extract_timestamp".to_string()],
        Some(values) if values.is_empty() => {
            bail!("{RULE_ID} option functions: must not be empty")
        }
        Some(values) => validate::unique_names(values, "functions", "function")?,
    };
    let (where_clause, join_clause, order_clause) = validate::clauses(opts.clauses.as_deref())?;
    let mut paths = opts.schema_catalog_paths.clone();
    if !opts.schema_catalog_path.trim().is_empty() {
        paths.push(opts.schema_catalog_path.clone());
    }
    paths.sort();
    paths.dedup();
    Ok(CompiledOptions {
        schema_catalog_paths: paths,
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
        functions,
        require_primary_key: opts.require_argument_is_primary_key.unwrap_or(true),
        where_clause,
        join_clause,
        order_clause,
        extras: validate::extras(&opts.extra_generated_columns)?,
    })
}
