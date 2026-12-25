use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{require_catalog_path, AllowEntry, AllowList};
use regex::Regex;
use serde::Deserialize;

mod scan;

pub use scan::{evaluate, Evaluation};

pub const RULE_ID: &str = "postgres-required-comments";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Table,
    View,
    MaterializedView,
    Column,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub schema_catalog_path: String,
    pub objects: Option<Vec<String>>,
    pub column_name_patterns: Vec<String>,
    pub exempt_column_name_patterns: Vec<String>,
    pub min_length: Option<i64>,
    pub allow: Vec<AllowEntry>,
}

pub struct Compiled {
    pub schema_catalog_path: String,
    pub objects: Vec<ObjectKind>,
    pub(crate) column_name_patterns: Vec<Regex>,
    pub(crate) exempt_column_name_patterns: Vec<Regex>,
    pub(crate) min_length: u64,
    pub(crate) allow: AllowList,
}

pub fn compile_options(opts: &Options) -> Result<Compiled> {
    require_catalog_path(RULE_ID, &opts.schema_catalog_path)?;
    let min_length = u64::try_from(opts.min_length.unwrap_or(1)).unwrap_or(0);
    if min_length < 1 {
        bail!("{RULE_ID} option minLength: must be at least 1");
    }
    Ok(Compiled {
        schema_catalog_path: opts.schema_catalog_path.clone(),
        objects: compile_objects(opts.objects.as_deref())?,
        column_name_patterns: compile_patterns("columnNamePatterns", &opts.column_name_patterns)?,
        exempt_column_name_patterns: compile_patterns(
            "exemptColumnNamePatterns",
            &opts.exempt_column_name_patterns,
        )?,
        min_length,
        allow: AllowList::compile(RULE_ID, opts.allow.clone())?,
    })
}

fn compile_objects(objects: Option<&[String]>) -> Result<Vec<ObjectKind>> {
    let Some(objects) = objects else {
        return Ok(vec![ObjectKind::Table]);
    };
    if objects.is_empty() {
        bail!("{RULE_ID} option objects: must not be empty");
    }
    let mut kinds = Vec::new();
    for raw in objects {
        let kind = parse_object(raw)?;
        if kinds.contains(&kind) {
            bail!("{RULE_ID} option objects: duplicate entry {raw}");
        }
        kinds.push(kind);
    }
    Ok(kinds)
}

fn parse_object(raw: &str) -> Result<ObjectKind> {
    match raw {
        "table" => Ok(ObjectKind::Table),
        "view" => Ok(ObjectKind::View),
        "materialized-view" => Ok(ObjectKind::MaterializedView),
        "column" => Ok(ObjectKind::Column),
        _ => bail!("{RULE_ID} option objects: unknown value {raw}"),
    }
}

fn compile_patterns(option: &str, patterns: &[String]) -> Result<Vec<Regex>> {
    patterns
        .iter()
        .map(|pattern| {
            Regex::new(pattern).map_err(|error| {
                anyhow::anyhow!("{RULE_ID} option {option}: invalid regex {pattern}: {error}")
            })
        })
        .collect()
}

impl Compiled {
    /// Report stale entries at their lines in the config.
    pub fn with_config_entries(
        mut self,
        config: no_mistakes_rule_kernel::config_entries::ConfigEntries,
    ) -> Self {
        self.allow = self.allow.with_config_entries(config);
        self
    }

    pub fn can_audit_exemptions(
        &self,
        catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    ) -> bool {
        self.objects.contains(&ObjectKind::Column)
            && catalog.coverage() == no_mistakes_postgres_engine::CatalogCoverage::Complete
            && catalog.skipped().is_empty()
    }
}

#[cfg(test)]
mod tests;
