use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{require_catalog_path, AllowEntry, AllowList};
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
    pub fn schema_catalog_path(&self) -> &str {
        &self.schema_catalog_path
    }
}

pub fn compile(opts: &Options, message: Option<String>) -> Result<Compiled> {
    require_catalog_path(RULE_ID, &opts.schema_catalog_path)?;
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
