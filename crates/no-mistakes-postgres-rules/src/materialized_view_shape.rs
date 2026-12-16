use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{AllowEntry, AllowList};
use no_mistakes_postgres_sql::idents::parse_relation_identity;
use serde::Deserialize;
use std::collections::BTreeSet;

mod scan;

pub use scan::{evaluate, evaluate_audited, usable};

pub const RULE_ID: &str = "postgres-materialized-view-shape";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BaseTable {
    pub table: String,
    pub reason: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub schema_catalog_path: String,
    pub sql_include: Vec<String>,
    pub min_additional_indexes: Option<u64>,
    pub window_functions: Vec<String>,
    pub allow_base_tables: Vec<BaseTable>,
    pub allow: Vec<AllowEntry>,
}

pub struct Compiled {
    pub path: String,
    pub report_unknown_indexes: bool,
    pub(super) additional: u64,
    pub(super) functions: Vec<String>,
    pub(super) base_tables: Vec<BaseTable>,
    pub(super) allow: AllowList,
}

pub fn compile(options: &Options) -> Result<Compiled> {
    let mut seen = BTreeSet::new();
    for entry in &options.allow_base_tables {
        if entry.table.trim().is_empty() || entry.reason.trim().is_empty() {
            bail!("{RULE_ID} option allowBaseTables: each table needs a nonempty name and reason");
        }
        if !seen.insert(entry.table.clone()) {
            bail!(
                "{RULE_ID} option allowBaseTables: duplicate table {}",
                entry.table
            );
        }
    }
    if options
        .window_functions
        .iter()
        .any(|name| name.trim().is_empty())
    {
        bail!("{RULE_ID} option windowFunctions: names must not be empty");
    }
    let functions = options
        .window_functions
        .iter()
        .map(|name| {
            parse_relation_identity(name).ok_or_else(|| {
                anyhow::anyhow!(
                    "{RULE_ID} option windowFunctions: expected a PostgreSQL function name, found {name}"
                )
            })
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Compiled {
        path: options.schema_catalog_path.clone(),
        report_unknown_indexes: true,
        additional: options.min_additional_indexes.unwrap_or(1),
        functions,
        base_tables: options.allow_base_tables.clone(),
        allow: AllowList::compile(RULE_ID, options.allow.clone())?,
    })
}

#[cfg(test)]
mod tests;
