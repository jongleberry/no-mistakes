use crate::function_name::normalize_function_name;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{AllowEntry, AllowList, TriggerEvent, TriggerTiming};
use serde::Deserialize;

use sqlparser::ast::Expr;
use std::collections::BTreeMap;

mod predicate;
mod scan;

pub use scan::evaluate;

pub const RULE_ID: &str = "postgres-column-requires-trigger";

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub schema_catalog_path: String,
    pub sql_include: Vec<String>,
    pub requirements: Vec<RequirementOptions>,
    pub allow: Vec<AllowEntry>,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct RequirementOptions {
    pub column: String,
    pub function: String,
    pub timing: Option<String>,
    pub events: Option<Vec<String>>,
    pub for_each_row: Option<bool>,
    pub when_by_table: BTreeMap<String, String>,
    pub allow_column_list: Option<bool>,
}

pub struct Compiled {
    pub schema_catalog_path: String,
    pub(crate) requirements: Vec<Requirement>,
    pub(crate) allow: AllowList,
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

pub(crate) struct Requirement {
    pub(crate) column: String,
    pub(crate) function: String,
    pub(crate) timing: TriggerTiming,
    pub(crate) events: Vec<TriggerEvent>,
    pub(crate) for_each_row: bool,
    when_by_table: BTreeMap<String, Expr>,
    pub(crate) allow_column_list: bool,
}

pub fn compile_options(opts: &Options) -> Result<Compiled> {
    let requirements = opts
        .requirements
        .iter()
        .map(compile_requirement)
        .collect::<Result<Vec<_>>>()?;
    Ok(Compiled {
        schema_catalog_path: opts.schema_catalog_path.clone(),
        requirements,
        allow: AllowList::compile(RULE_ID, opts.allow.clone())?,
    })
}

fn compile_requirement(requirement: &RequirementOptions) -> Result<Requirement> {
    if requirement.column.trim().is_empty() {
        bail!("{RULE_ID} option column: required");
    }
    if requirement.function.trim().is_empty() {
        bail!("{RULE_ID} option function: required");
    }
    let events = parse_events(requirement.events.as_deref())?;
    let for_each_row = requirement.for_each_row.unwrap_or(true);
    if for_each_row && events.contains(&TriggerEvent::Truncate) {
        bail!("{RULE_ID} option forEachRow: truncate triggers are FOR EACH STATEMENT");
    }
    let mut when_by_table = BTreeMap::new();
    for (table, sql) in &requirement.when_by_table {
        let expr = predicate::parse(sql)
            .map_err(|error| anyhow::anyhow!("{RULE_ID} option whenByTable.{table}: {error}"))?;
        when_by_table.insert(table.clone(), expr);
    }
    Ok(Requirement {
        when_by_table,
        column: requirement.column.clone(),
        function: normalize_function_name(&requirement.function),
        timing: parse_timing(requirement.timing.as_deref().unwrap_or("before"))?,
        events,
        for_each_row,
        allow_column_list: requirement.allow_column_list.unwrap_or(false),
    })
}

fn parse_timing(raw: &str) -> Result<TriggerTiming> {
    match raw {
        "before" => Ok(TriggerTiming::Before),
        "after" => Ok(TriggerTiming::After),
        "instead-of" => Ok(TriggerTiming::InsteadOf),
        _ => bail!("{RULE_ID} option timing: unknown value {raw}"),
    }
}

fn parse_events(events: Option<&[String]>) -> Result<Vec<TriggerEvent>> {
    let Some(events) = events else {
        return Ok(vec![TriggerEvent::Update]);
    };
    if events.is_empty() {
        bail!("{RULE_ID} option events: must not be empty");
    }
    events.iter().map(|event| parse_event(event)).collect()
}

fn parse_event(raw: &str) -> Result<TriggerEvent> {
    match raw {
        "insert" => Ok(TriggerEvent::Insert),
        "update" => Ok(TriggerEvent::Update),
        "delete" => Ok(TriggerEvent::Delete),
        "truncate" => Ok(TriggerEvent::Truncate),
        _ => bail!("{RULE_ID} option events: unknown event {raw}"),
    }
}

#[cfg(test)]
mod tests;
