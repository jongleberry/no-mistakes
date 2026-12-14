use super::{column_bounds, view_bounds::ViewBoundMode, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{
    AllowEntry, AllowList, EmbeddedSqlOptions, PostgresSchemaOptions, SqlBoundKind,
    SqlIdentifierAssertion, TrustedSqlTag,
};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum BodyPolicy {
    #[default]
    Ignore,
    #[serde(alias = "require-bound")]
    Advise,
    Report,
}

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
    pub raw_sql_tags: Vec<TrustedSqlTag>,
    pub sql_identifier_assertions: Vec<SqlIdentifierAssertion>,
    pub unanalyzable_sql: String,
    pub schema_catalog_path: String,
    pub statements: Option<Vec<String>>,
    pub allow: Vec<AllowEntry>,
    pub view_bounds: BTreeMap<String, ViewBoundMode>,
    pub column_bounds: BTreeMap<String, column_bounds::ColumnBound>,
    pub report_unverified_column_bounds: bool,
    pub complete_set_writes: BTreeMap<String, String>,
    pub materialized_bodies: BodyPolicy,
    pub max_domain_rows: Option<u64>,
}

pub struct CompiledOptions {
    pub schema: PostgresSchemaOptions,
    pub embedded: EmbeddedSqlOptions,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
    pub schema_catalog_path: String,
    pub statements: Vec<SqlBoundKind>,
    pub allow: AllowList,
    pub view_bounds: BTreeMap<String, ViewBoundMode>,
    pub column_bounds: BTreeMap<String, column_bounds::ColumnBound>,
    pub report_unverified_column_bounds: bool,
    pub complete_set_writes: BTreeMap<String, String>,
    pub materialized_bodies: BodyPolicy,
    pub max_domain_rows: Option<u64>,
}

pub fn compile_options(opts: &RuleOptions) -> Result<CompiledOptions> {
    let (fail_unanalyzable, advise_unanalyzable) = parse_unanalyzable_sql(&opts.unanalyzable_sql)?;
    Ok(CompiledOptions {
        schema: PostgresSchemaOptions {
            sql_include: opts.sql_include.clone(),
        },
        embedded: EmbeddedSqlOptions::configured(&opts.import_specifier, &opts.executor_names)
            .with_extra_executor_names(opts.extra_executor_names.as_deref())
            .with_exclude_executor_names(&opts.exclude_executor_names)
            .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
            .with_trusted_sql_tags(&opts.trusted_sql_tags)
            .with_sql_identifier_assertions(&opts.sql_identifier_assertions)
            .with_raw_sql_tags(&opts.raw_sql_tags),
        fail_unanalyzable,
        advise_unanalyzable,
        schema_catalog_path: opts.schema_catalog_path.clone(),
        statements: statement_kinds(opts.statements.as_deref())?,
        allow: AllowList::compile(RULE_ID, opts.allow.clone())?,
        view_bounds: opts.view_bounds.clone(),
        column_bounds: opts.column_bounds.clone(),
        report_unverified_column_bounds: opts.report_unverified_column_bounds,
        complete_set_writes: opts.complete_set_writes.clone(),
        materialized_bodies: opts.materialized_bodies,
        max_domain_rows: opts.max_domain_rows,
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

fn statement_kinds(configured: Option<&[String]>) -> Result<Vec<SqlBoundKind>> {
    let Some(configured) = configured else {
        return Ok(vec![
            SqlBoundKind::Select,
            SqlBoundKind::Update,
            SqlBoundKind::Delete,
        ]);
    };
    if configured.is_empty() {
        bail!("{RULE_ID} option statements: must name at least one of select, update, delete");
    }
    let mut kinds = Vec::new();
    for name in configured {
        let kind = match name.trim().to_ascii_lowercase().as_str() {
            "select" => SqlBoundKind::Select,
            "update" => SqlBoundKind::Update,
            "delete" => SqlBoundKind::Delete,
            _ => bail!("{RULE_ID} option statements: unknown statement {name}; use select, update or delete"),
        };
        if kinds.contains(&kind) {
            bail!("{RULE_ID} option statements: duplicate entry {name}");
        }
        kinds.push(kind);
    }
    Ok(kinds)
}

#[cfg(test)]
mod tests;
