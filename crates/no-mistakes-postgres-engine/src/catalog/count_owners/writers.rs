use super::shape::Increment;
use crate::catalog::{
    trigger_functions::TriggerFunctions, CatalogObjectRef, SchemaCatalog, TriggerEvent,
};
use std::collections::{btree_map::Entry, BTreeMap, BTreeSet};

mod effects;
mod targets;

use effects::{effects, Effects, WriteEffect};

type TriggerKey<'a> = (&'a String, &'a String);
type Increments<'a> = BTreeMap<TriggerKey<'a>, &'a Increment>;

pub(super) struct WriterCounts {
    exact: BTreeMap<String, BTreeMap<String, usize>>,
    entire_table: BTreeSet<String>,
}

impl WriterCounts {
    pub(super) fn has_one(&self, table: &str, column: &str) -> bool {
        !self.entire_table.contains(table)
            && self
                .exact
                .get(table)
                .and_then(|columns| columns.get(column))
                == Some(&1)
    }

    pub(super) fn record(&mut self, relation: &str, event: TriggerEvent, columns: &[String]) {
        if event != TriggerEvent::Update || columns.is_empty() {
            self.entire_table.insert(relation.into());
        } else {
            let entry = self.exact.entry(relation.into()).or_default();
            for column in columns {
                *entry.entry(column.clone()).or_default() += 1;
            }
        }
    }
}

pub(super) fn collect<'a>(
    catalog: &'a SchemaCatalog,
    diagnostics: &mut Vec<(CatalogObjectRef, String)>,
) -> Collected<'a> {
    let initial_diagnostic_count = diagnostics.len();
    let functions = TriggerFunctions::new(catalog);
    let mut parsed = BTreeMap::new();
    let mut resolved = Vec::new();
    let mut counts = WriterCounts {
        exact: BTreeMap::new(),
        entire_table: BTreeSet::new(),
    };
    for table in catalog.tables() {
        for trigger in &table.triggers {
            let object = || CatalogObjectRef::Trigger {
                table: table.name.clone(),
                trigger: trigger.name.clone(),
            };
            let Some(function) = functions.resolve(table, trigger) else {
                diagnostics.push((
                    object(),
                    format!(
                        "trigger function {} could not be resolved",
                        trigger.function
                    ),
                ));
                continue;
            };
            let parsed_effects = match parsed.entry(&function.key) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => entry.insert(effects(function)),
            };
            let parsed_effects = match parsed_effects {
                Ok(effects) => effects,
                Err(reason) => {
                    diagnostics.push((
                        object(),
                        format!("trigger function {}: {reason}", function.key),
                    ));
                    continue;
                }
            };
            resolved.push(((&table.name, &trigger.name), &function.key));
            for write in &parsed_effects.writes {
                if let Err(reason) = targets::record(catalog, &mut counts, write) {
                    diagnostics.push((
                        object(),
                        format!("trigger function {} {reason}", function.key),
                    ));
                }
            }
        }
    }
    Collected {
        parsed,
        resolved,
        counts,
        complete: diagnostics.len() == initial_diagnostic_count,
    }
}

pub(super) struct Collected<'a> {
    parsed: BTreeMap<&'a String, Result<Effects, &'static str>>,
    resolved: Vec<(TriggerKey<'a>, &'a String)>,
    pub(super) counts: WriterCounts,
    pub(super) complete: bool,
}

impl Collected<'_> {
    pub(super) fn increments(&self) -> Increments<'_> {
        self.resolved
            .iter()
            .filter_map(|(trigger, function)| {
                Some((
                    *trigger,
                    self.parsed[function].as_ref().ok()?.increment.as_ref()?,
                ))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests;
