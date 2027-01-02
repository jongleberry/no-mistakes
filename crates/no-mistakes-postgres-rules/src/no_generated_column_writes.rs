//! Generated and trigger-maintained column write policy.
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, PostgresSchemaOptions, TrustedSqlTag};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
#[cfg(test)]
#[macro_use]
mod tests;
mod catalog;
mod scan;
pub use scan::{
    call_anchors, extend_unanalyzable, extend_writes, judge, Catalogs, Evaluation,
    PositionalUncertainty, WriteScan,
};
pub const RULE_ID: &str = "postgres-no-generated-column-writes";
#[derive(Deserialize, Default, Clone)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ExtraGeneratedColumn {
    pub table: String,
    pub column: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub sql_include: Vec<String>,
    pub schema_catalog_path: String,
    pub sql_include_locked: bool,
    pub include: Vec<String>,
    pub import_specifier: Option<String>,
    pub executor_names: Vec<String>,
    pub extra_executor_names: Option<Vec<String>>,
    pub exclude_executor_names: Vec<String>,
    pub executor_factory_names: Vec<String>,
    pub executor_type_names: Vec<String>,
    pub trusted_sql_tags: Vec<TrustedSqlTag>,
    pub extra_generated_columns: Vec<ExtraGeneratedColumn>,
    pub trigger_maintained_columns: Vec<String>,
    pub unanalyzable_sql: String,
}

pub struct CompiledPolicy {
    pub schema: PostgresSchemaOptions,
    pub schema_catalog_path: String,
    pub embedded: EmbeddedSqlOptions,
    pub policy: Policy,
    pub fail_unanalyzable: bool,
    pub advise_unanalyzable: bool,
}

#[derive(Default)]
pub struct Policy {
    extra_generated_columns: Vec<ExtraGeneratedColumn>,
    trigger_maintained_columns: Vec<String>,
}
impl Policy {
    pub fn new(extra: &[ExtraGeneratedColumn], trigger: &[String]) -> Result<Self> {
        Ok(Self {
            extra_generated_columns: extra.to_vec(),
            trigger_maintained_columns: trigger_columns(trigger)?,
        })
    }
    pub fn has_trigger_columns(&self) -> bool {
        !self.trigger_maintained_columns.is_empty()
    }
}

pub fn compile_options(opts: &Options) -> Result<CompiledPolicy> {
    let embedded = EmbeddedSqlOptions::configured(
        opts.import_specifier.as_deref().unwrap_or_default(),
        &opts.executor_names,
    )
    .with_extra_executor_names(opts.extra_executor_names.as_deref())
    .with_exclude_executor_names(&opts.exclude_executor_names)
    .with_scoped_executors(&opts.executor_factory_names, &opts.executor_type_names)
    .with_trusted_sql_tags(&opts.trusted_sql_tags);
    Ok(CompiledPolicy {
        schema_catalog_path: opts.schema_catalog_path.clone(),
        schema: PostgresSchemaOptions {
            sql_include: no_mistakes_postgres_sql::sql_include_policy::effective_sql_include(
                &opts.sql_include,
                opts.sql_include_locked,
            ),
        },
        embedded,
        policy: Policy::new(
            &opts.extra_generated_columns,
            &opts.trigger_maintained_columns,
        )?,
        fail_unanalyzable: no_mistakes_postgres_engine::rule_options::fail_unanalyzable_sql(
            RULE_ID,
            &opts.unanalyzable_sql,
        )?,
        advise_unanalyzable: opts.unanalyzable_sql.trim().eq_ignore_ascii_case("advise"),
    })
}

fn trigger_columns(values: &[String]) -> Result<Vec<String>> {
    let mut names = Vec::new();
    let mut seen = Vec::new();
    for value in values {
        let name = value.trim();
        if name.is_empty() {
            bail!("{RULE_ID} option triggerMaintainedColumns: empty column name");
        }
        let key = name.to_ascii_lowercase();
        if seen.contains(&key) {
            bail!("{RULE_ID} option triggerMaintainedColumns: duplicate entry {key}");
        }
        seen.push(key);
        names.push(name.to_string());
    }
    Ok(names)
}

fn finding(file: &str, line: usize, table: &str, column: &str) -> RuleFinding {
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: do not write generated column `{table}.{column}`; \
PostgreSQL computes GENERATED ALWAYS columns — omit it from INSERT/UPDATE and write the source column instead"
        ),
        import: Some(format!("{table}.{column}")),
        target: Some(column.to_string()), uncovered_lines: Vec::new()
    }
}

fn trigger_finding(file: &str, line: usize, table: &str, column: &str) -> RuleFinding {
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: do not write trigger-maintained column `{table}.{column}`; \
it is listed in triggerMaintainedColumns, so the database sets it — remove it from the INSERT/UPDATE"
        ),
        import: Some(format!("{table}.{column}")),
        target: Some(column.to_string()), uncovered_lines: Vec::new()
    }
}

fn unanalyzable_finding(file: &str, line: usize) -> RuleFinding {
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: executed SQL is not statically recoverable, so a write to a generated or trigger-maintained column cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore"
        ),
        import: None,
        target: Some("unanalyzable".to_string()), uncovered_lines: Vec::new()
    }
}

pub fn unanalyzable_explain_finding(file: &str, line: usize) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: EXPLAIN options could not be statically evaluated, so a write to a generated or trigger-maintained column cannot be ruled out; pass explicit known EXPLAIN options or set unanalyzableSql: ignore"
        ),
        import: None,
        target: Some("unanalyzable".to_string()),
        uncovered_lines: Vec::new(),
    }
}
