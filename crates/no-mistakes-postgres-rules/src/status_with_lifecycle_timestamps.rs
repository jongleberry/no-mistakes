use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{require_catalog_path, AllowEntry, AllowList};
use serde::Deserialize;

mod scan;

pub use scan::{evaluate, first_unknown_type};

pub const RULE_ID: &str = "postgres-status-with-lifecycle-timestamps";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub schema_catalog_path: String,
    pub status_columns: Vec<String>,
    pub lifecycle_verbs: Vec<String>,
    pub min_lifecycle_columns: Option<i64>,
    pub allow: Vec<AllowEntry>,
}

pub struct Compiled {
    pub schema_catalog_path: String,
    pub(super) status_columns: Vec<String>,
    pub(super) lifecycle_verbs: Vec<String>,
    pub(super) min_lifecycle_columns: usize,
    pub(super) allow: AllowList,
    pub(super) message: Option<String>,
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
}

pub fn compile_options(opts: &Options, message: Option<String>) -> Result<Compiled> {
    require_catalog_path(RULE_ID, &opts.schema_catalog_path)?;
    let min_lifecycle_columns =
        usize::try_from(opts.min_lifecycle_columns.unwrap_or(2)).unwrap_or(0);
    if min_lifecycle_columns < 1 {
        bail!("{RULE_ID} option minLifecycleColumns: must be at least 1");
    }
    Ok(Compiled {
        schema_catalog_path: opts.schema_catalog_path.clone(),
        status_columns: compile_words("statusColumns", &opts.status_columns, true)?,
        lifecycle_verbs: compile_words("lifecycleVerbs", &opts.lifecycle_verbs, false)?,
        min_lifecycle_columns,
        allow: AllowList::compile(RULE_ID, opts.allow.clone())?,
        message,
    })
}

fn compile_words(option: &str, words: &[String], required: bool) -> Result<Vec<String>> {
    if required && words.is_empty() {
        bail!("{RULE_ID} option {option}: must not be empty");
    }
    let mut compiled = Vec::new();
    for word in words {
        let word = word.trim();
        if word.is_empty() {
            bail!("{RULE_ID} option {option}: empty string");
        }
        if compiled.iter().any(|existing: &String| existing == word) {
            bail!("{RULE_ID} option {option}: duplicate entry {word}");
        }
        compiled.push(word.to_string());
    }
    Ok(compiled)
}

#[cfg(test)]
mod tests;
