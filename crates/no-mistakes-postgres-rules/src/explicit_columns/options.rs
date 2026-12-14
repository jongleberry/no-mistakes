use super::{StarPolicy, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, PostgresSchemaOptions, TrustedSqlTag};
use serde::Deserialize;

const DEFAULT_WHOLE_ROW: &[&str] = &[
    "row_to_json",
    "to_json",
    "to_jsonb",
    "json_agg",
    "jsonb_agg",
];

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RuleOptions {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
    pub sql_include: Vec<String>,
    pub import_specifier: String,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<TrustedSqlTag>,
    pub unanalyzable_sql: String,
    pub schema_catalog_path: String,
    pub max_columns: Option<i64>,
    pub relations: Vec<String>,
    pub allow_whole_row_functions: Option<Vec<String>>,
    pub check_returning: Option<bool>,
}

pub struct CompiledOptions {
    pub schema: PostgresSchemaOptions,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
    pub schema_catalog_path: String,
    pub policy: StarPolicy,
}

pub fn compile_options(opts: &RuleOptions) -> Result<CompiledOptions> {
    let max_columns = match opts.max_columns {
        Some(value) if value < 0 => {
            bail!("{RULE_ID} option maxColumns: must be zero or greater")
        }
        Some(value) => u32::try_from(value).map_err(|_| {
            anyhow::anyhow!("{RULE_ID} option maxColumns: must be at most {}", u32::MAX)
        })?,
        None => 12,
    };
    let (fail_unanalyzable, advise_unanalyzable) = parse_unanalyzable_sql(&opts.unanalyzable_sql)?;
    Ok(CompiledOptions {
        schema: PostgresSchemaOptions {
            sql_include: opts.sql_include.clone(),
        },
        fail_unanalyzable,
        advise_unanalyzable,
        schema_catalog_path: opts.schema_catalog_path.clone(),
        policy: StarPolicy {
            embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
                .with_extra_executor_names(opts.extra_executor_names.as_deref())
                .with_exclude_executor_names(&opts.exclude_executor_names)
                .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
                .with_trusted_sql_tags(&opts.trusted_sql_tags),
            max_columns,
            relations: unique_names(&opts.relations, "relations", "relation")?,
            whole_row_functions: match &opts.allow_whole_row_functions {
                Some(values) => unique_names(values, "allowWholeRowFunctions", "function")?,
                None => DEFAULT_WHOLE_ROW
                    .iter()
                    .map(|name| (*name).to_string())
                    .collect(),
            },
            check_returning: opts.check_returning.unwrap_or(true),
        },
    })
}

fn parse_unanalyzable_sql(value: &str) -> Result<(bool, bool)> {
    match value.trim() {
        "" => Ok((true, false)),
        other if other.eq_ignore_ascii_case("fail") => Ok((true, false)),
        other if other.eq_ignore_ascii_case("ignore") => Ok((false, false)),
        other if other.eq_ignore_ascii_case("advise") => Ok((false, true)),
        other => {
            bail!("{RULE_ID}: unanalyzableSql must be `fail`, `ignore`, or `advise`, got `{other}`")
        }
    }
}

fn unique_names(values: &[String], option: &str, noun: &str) -> Result<Vec<String>> {
    let mut names = Vec::new();
    for value in values {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            bail!("{RULE_ID} option {option}: empty {noun} name");
        }
        let key = trimmed.to_ascii_lowercase();
        if names.iter().any(|existing: &String| existing == &key) {
            bail!("{RULE_ID} option {option}: duplicate entry {key}");
        }
        names.push(key);
    }
    Ok(names)
}

#[cfg(test)]
mod tests;
