use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{AllowEntry, AllowList};
use serde::Deserialize;

mod normalize;
mod scan;
mod search_path;
mod token_class;

pub use scan::evaluate;

pub const RULE_ID: &str = "postgres-duplicate-function-body";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    schema_catalog_path: String,
    #[serde(rename = "sqlInclude")]
    _sql_include: Vec<String>,
    min_cluster_size: Option<i64>,
    min_tokens: Option<i64>,
    normalize_identifiers: Option<bool>,
    normalize_raise: Option<bool>,
    keep_identifiers: Vec<String>,
    allow: Vec<AllowEntry>,
}

pub struct Compiled {
    schema_catalog_path: String,
    min_cluster_size: usize,
    min_tokens: usize,
    message: Option<String>,
    settings: normalize::Settings,
    allow: AllowList,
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

    pub fn set_report_path(&mut self, path: &str) {
        self.schema_catalog_path = path.to_owned();
    }

    pub fn schema_catalog_path(&self) -> &str {
        &self.schema_catalog_path
    }
}

pub fn compile(opts: &Options, message: Option<String>) -> Result<Compiled> {
    Ok(Compiled {
        schema_catalog_path: opts.schema_catalog_path.clone(),
        min_cluster_size: minimum("minClusterSize", opts.min_cluster_size.unwrap_or(2), 2)?,
        min_tokens: minimum("minTokens", opts.min_tokens.unwrap_or(1), 1)?,
        message,
        settings: normalize::Settings {
            normalize_identifiers: opts.normalize_identifiers.unwrap_or(true),
            normalize_raise: opts.normalize_raise.unwrap_or(true),
            keep_identifiers: opts
                .keep_identifiers
                .iter()
                .map(|word| word.to_ascii_uppercase())
                .collect(),
        },
        allow: AllowList::compile(RULE_ID, opts.allow.clone())?,
    })
}

fn minimum(option: &str, value: i64, floor: i64) -> Result<usize> {
    if value < floor {
        bail!("{RULE_ID} option {option}: must be at least {floor}");
    }
    Ok(value as usize)
}

#[cfg(test)]
mod coverage;
#[cfg(test)]
mod tests;
