use crate::catalog::{decoded_parts, CatalogTrigger, SchemaCatalog, TriggerEvent, TriggerTiming};
use no_mistakes_postgres_sql::statement_facts::{
    SqlTriggerEvent, SqlTriggerFact, SqlTriggerPeriod,
};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Project active baseline triggers from a complete `SchemaCatalog`, including
/// row-level triggers inherited along declarative `partition_of` chains.
pub fn catalog_triggers(catalog: &SchemaCatalog) -> Vec<SqlTriggerFact> {
    let mut facts = Vec::new();
    for table in catalog.tables() {
        let mut seen_names = BTreeSet::new();
        for trigger in &table.triggers {
            let fact = to_trigger_fact(&table.name, trigger);
            seen_names.insert(fact.name.clone());
            facts.push(fact);
        }
        let mut visited = BTreeSet::new();
        visited.insert(table.name.clone());
        let mut current = table;
        while let Some(parent_ref) = current.partition_of.as_deref() {
            let Some(parent) = catalog.proven_relation(parent_ref) else {
                break;
            };
            if !visited.insert(parent.name.clone()) {
                break;
            }
            for trigger in parent
                .triggers
                .iter()
                .filter(|trigger| trigger.for_each_row)
            {
                let fact = to_trigger_fact(&table.name, trigger);
                if seen_names.insert(fact.name.clone()) {
                    facts.push(fact);
                }
            }
            current = parent;
        }
    }
    facts
}

fn to_trigger_fact(table_name: &str, trigger: &CatalogTrigger) -> SqlTriggerFact {
    let bare_table = decoded_parts(table_name).pop().unwrap_or_default();
    let name = decoded_parts(&trigger.name)
        .pop()
        .unwrap_or_else(|| trigger.name.clone());
    SqlTriggerFact {
        table: bare_table,
        catalog_table: table_name.to_string(),
        function: trigger.function.clone(),
        period: match trigger.timing {
            TriggerTiming::Before => SqlTriggerPeriod::Before,
            TriggerTiming::After => SqlTriggerPeriod::After,
            TriggerTiming::InsteadOf => SqlTriggerPeriod::InsteadOf,
        },
        for_each_row: trigger.for_each_row,
        events: trigger
            .events
            .iter()
            .map(|event| match event {
                TriggerEvent::Insert => SqlTriggerEvent::Insert,
                TriggerEvent::Delete => SqlTriggerEvent::Delete,
                TriggerEvent::Truncate => SqlTriggerEvent::Truncate,
                TriggerEvent::Update => SqlTriggerEvent::Update {
                    columns: trigger.update_columns.clone(),
                },
            })
            .collect(),
        line: 1,
        column: 1,
        name,
        removed: false,
        source_path: PathBuf::new(),
    }
}

#[cfg(test)]
#[path = "catalog_triggers_tests.rs"]
mod tests;
