use super::table::Comparison;
use crate::catalog::expressions::normalize_expression;
use crate::catalog::names::normalize_identifier;
use crate::catalog::snapshot::{SnapshotTable, SnapshotTrigger};
use crate::catalog::trigger::{parse_trigger, ParsedTrigger};
use no_mistakes_postgres_sql::{SchemaCoverageCategory as Category, SchemaRelation};
use std::collections::BTreeMap;

pub(super) fn merge(
    relation: &SchemaRelation,
    baseline: &SnapshotTable,
    candidate: &SnapshotTable,
    catalog_schema: Option<&str>,
    context: &mut Comparison<'_>,
) {
    let base_by_key = index_by_key(&baseline.triggers);
    let cand_by_key = index_by_key(&candidate.triggers);
    let mut keys: BTreeMap<String, &str> = BTreeMap::new();
    for (key, (name, _)) in &base_by_key {
        keys.insert(key.clone(), *name);
    }
    for (key, (name, _)) in &cand_by_key {
        keys.entry(key.clone()).or_insert(*name);
    }
    for (key, name) in keys {
        let base = base_by_key.get(&key).map(|(_, trigger)| *trigger);
        let cand = cand_by_key.get(&key).map(|(_, trigger)| *trigger);
        if let (Some(base), Some(cand)) = (base, cand) {
            if same_trigger(relation, &key, base, cand, catalog_schema) {
                continue;
            }
        }
        let provenance = relation
            .triggers
            .get(&key)
            .map_or(&relation.provenance, |trigger| &trigger.provenance);
        context.record(
            ("trigger", Some(name)),
            Some(Category::Triggers),
            provenance,
            "definition",
            &base.map(|trigger| trigger.definition.as_str()),
            &cand.map(|trigger| trigger.definition.as_str()),
        );
    }
}

fn index_by_key(
    triggers: &BTreeMap<String, SnapshotTrigger>,
) -> BTreeMap<String, (&str, &SnapshotTrigger)> {
    triggers
        .iter()
        .map(|(name, trigger)| (normalize_identifier(name), (name.as_str(), trigger)))
        .collect()
}

fn same_trigger(
    relation: &SchemaRelation,
    key: &str,
    base: &SnapshotTrigger,
    cand: &SnapshotTrigger,
    catalog_schema: Option<&str>,
) -> bool {
    let Some(base_parsed) = parsed_of(base) else {
        return base.definition.trim() == cand.definition.trim();
    };
    let Some(cand_parsed) = parsed_of(cand) else {
        return base.definition.trim() == cand.definition.trim();
    };
    let mut base_events = base_parsed.events.clone();
    let mut cand_events = cand_parsed.events.clone();
    base_events.sort_by_key(|event| format!("{event:?}"));
    cand_events.sort_by_key(|event| format!("{event:?}"));
    let base_when = base_parsed
        .when
        .as_deref()
        .map(|expr| normalize_expression(expr.trim()));
    let cand_when = cand_parsed
        .when
        .as_deref()
        .map(|expr| normalize_expression(expr.trim()));
    base_parsed.timing == cand_parsed.timing
        && base_events == cand_events
        && base_parsed.update_columns == cand_parsed.update_columns
        && base_parsed.for_each_row == cand_parsed.for_each_row
        && base_parsed.arguments == cand_parsed.arguments
        && base_when == cand_when
        && same_function(relation, key, &base_parsed, &cand_parsed, catalog_schema)
}

fn parsed_of(trigger: &SnapshotTrigger) -> Option<ParsedTrigger> {
    trigger
        .parsed
        .clone()
        .or_else(|| parse_trigger(&trigger.definition).ok())
}

fn same_function(
    relation: &SchemaRelation,
    key: &str,
    base: &ParsedTrigger,
    cand: &ParsedTrigger,
    catalog_schema: Option<&str>,
) -> bool {
    let (base_schema, base_name) = relation.triggers.get(key).map_or(
        (base.function_schema.as_deref(), base.function.as_str()),
        |replayed| {
            (
                Some(replayed.function.schema.as_str()),
                replayed.function.name.as_str(),
            )
        },
    );
    if base_name != cand.function {
        return false;
    }
    let cand_schema = match cand.function_schema.as_deref() {
        Some(schema) => return base_schema == Some(schema),
        None => catalog_schema,
    };
    match cand_schema {
        Some(schema) => matches!(base_schema, Some(base) if base == schema || base == "pg_catalog"),
        None => base_schema.is_none(),
    }
}

#[cfg(test)]
mod tests;
