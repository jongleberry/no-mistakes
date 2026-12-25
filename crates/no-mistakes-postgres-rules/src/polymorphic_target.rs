use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{require_catalog_path, AllowEntry, AllowList};

pub use no_mistakes_rule_kernel::config::rules::{
    PostgresPolymorphicTargetAllowEntry, PostgresPolymorphicTargetOptions,
};
pub use scan::evaluate;

mod scan;

pub const RULE_ID: &str = "postgres-polymorphic-target";

pub type Options = PostgresPolymorphicTargetOptions;

pub struct Compiled {
    pub(crate) type_suffix: String,
    pub(crate) id_suffix: String,
    pub(crate) allow: AllowList,
    pub(crate) message: Option<String>,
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

pub fn compile(options: &Options, message: Option<String>) -> Result<Compiled> {
    require_catalog_path(RULE_ID, &options.schema_catalog_path)?;
    if options.type_suffix.trim().is_empty() {
        bail!("{RULE_ID} option typeSuffix: must not be empty");
    }
    if options.id_suffix.trim().is_empty() {
        bail!("{RULE_ID} option idSuffix: must not be empty");
    }
    if options.type_suffix == options.id_suffix {
        bail!("{RULE_ID} options: typeSuffix and idSuffix must be different");
    }
    let entries = options
        .allow
        .iter()
        .map(|entry| {
            let object = format!("column:{}", entry.column);
            if !AllowList::valid_column_selector(&entry.column) {
                bail!(
                    "{RULE_ID} options.allow.column: expected table.column, got {}",
                    entry.column
                );
            }
            Ok(AllowEntry {
                object,
                reason: entry.reason.clone(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Compiled {
        type_suffix: options.type_suffix.clone(),
        id_suffix: options.id_suffix.clone(),
        allow: AllowList::compile(RULE_ID, entries)?,
        message: message.filter(|text| !text.trim().is_empty()),
    })
}

#[cfg(test)]
mod tests;
