use super::{Options, RULE_ID};
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{AllowEntry, AllowList};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;

pub struct Compiled {
    pub(super) requirements: Vec<Requirement>,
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

pub(super) struct Requirement {
    pub(super) pattern: GlobMatcher,
    pub(super) types: Vec<&'static str>,
}

pub fn compile(options: &Options, message: Option<String>) -> Result<Compiled> {
    let requirements = options.columns.iter().map(|requirement| {
        if requirement.pattern.trim().is_empty() || requirement.types.is_empty() {
            bail!("{RULE_ID} options.columns: pattern and types must be nonempty");
        }
        let types = requirement.types.iter().map(|data_type| {
            integer_type(data_type).ok_or_else(|| anyhow::anyhow!(
                "{RULE_ID} options.columns.types: unsupported integer type {data_type}; use smallint, integer, or bigint"
            ))
        }).collect::<Result<Vec<_>>>()?;
        Ok(Requirement {
            pattern: GlobMatcher::new(std::slice::from_ref(&requirement.pattern), RULE_ID)?,
            types,
        })
    }).collect::<Result<Vec<_>>>()?;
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
        requirements,
        allow: AllowList::compile(RULE_ID, entries)?,
        message,
    })
}

pub(super) fn integer_type(data_type: &str) -> Option<&'static str> {
    match data_type.trim().to_ascii_lowercase().as_str() {
        "smallint" | "int2" => Some("smallint"),
        "integer" | "int" | "int4" => Some("integer"),
        "bigint" | "int8" => Some("bigint"),
        _ => None,
    }
}
