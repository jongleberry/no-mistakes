use super::{WriteEffect, WriterCounts};
use crate::catalog::count_owners::hierarchy;
use crate::catalog::{names::split_name, CatalogTable, CatalogView, SchemaCatalog, TriggerEvent};
use std::collections::{BTreeMap, BTreeSet};

mod views;

type Recorded = BTreeMap<String, Option<BTreeSet<String>>>;

pub(super) fn record(
    catalog: &SchemaCatalog,
    counts: &mut WriterCounts,
    effect: &WriteEffect,
) -> Result<(), String> {
    let mut visited_views = BTreeSet::new();
    let mut recorded = Recorded::new();
    trace_target(
        catalog,
        &effect.write.relation,
        effect.write.event,
        &effect.write.columns,
        effect.only,
        &mut visited_views,
        &mut recorded,
    )?;
    for (relation, columns) in recorded {
        match columns {
            None => counts.record(&relation, TriggerEvent::Delete, &[]),
            Some(cols) => {
                let cols: Vec<_> = cols.into_iter().collect();
                counts.record(&relation, TriggerEvent::Update, &cols);
            }
        }
    }
    Ok(())
}

fn trace_target(
    catalog: &SchemaCatalog,
    relation: &str,
    event: TriggerEvent,
    columns: &[String],
    only: bool,
    visited_views: &mut BTreeSet<String>,
    recorded: &mut Recorded,
) -> Result<(), String> {
    let (schema, bare) = split_name(relation);
    if schema.is_some() {
        if let Some(table) = catalog.relation(relation) {
            return record_table(catalog, table, event, columns, only, recorded);
        }
        if let Some(view) = catalog.view_relation(relation) {
            return trace_view(
                catalog,
                view,
                relation,
                event,
                columns,
                visited_views,
                recorded,
            );
        }
        return Err(format!("writes to unresolved relation {relation}"));
    }
    let tables: Vec<_> = catalog
        .tables()
        .filter(|table| split_name(&table.name).1 == bare)
        .collect();
    let views: Vec<_> = catalog
        .views()
        .filter(|view| split_name(&view.name).1 == bare)
        .collect();
    if tables.is_empty() && views.is_empty() {
        return Err(format!("writes to unresolved relation {relation}"));
    }
    for table in tables {
        record_table(catalog, table, event, columns, only, recorded)?;
    }
    for view in views {
        trace_view(
            catalog,
            view,
            relation,
            event,
            columns,
            visited_views,
            recorded,
        )?;
    }
    Ok(())
}

fn trace_view(
    catalog: &SchemaCatalog,
    view: &CatalogView,
    raw_relation: &str,
    event: TriggerEvent,
    columns: &[String],
    visited_views: &mut BTreeSet<String>,
    recorded: &mut Recorded,
) -> Result<(), String> {
    if !visited_views.insert(view.name.clone()) {
        return Err(format!("writes through cyclic view {raw_relation}"));
    }
    let result =
        views::resolve_step(catalog, view, raw_relation, event, columns).and_then(|step| {
            trace_target(
                catalog,
                &step.relation,
                event,
                &step.columns,
                step.only,
                visited_views,
                recorded,
            )
        });
    visited_views.remove(&view.name);
    result
}

fn record_table(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    event: TriggerEvent,
    columns: &[String],
    only: bool,
    recorded: &mut Recorded,
) -> Result<(), String> {
    let mut affected = BTreeSet::from([table.name.clone()]);
    for parent in hierarchy::partition_ancestors(catalog, table)? {
        affected.insert(parent.name.clone());
    }
    for parent in hierarchy::inheritance_ancestors(catalog, table)? {
        affected.insert(parent.name.clone());
    }
    if !only || event == TriggerEvent::Insert {
        for descendant in hierarchy::partition_descendants(catalog, &table.name) {
            affected.insert(descendant.name.clone());
        }
    }
    if !only && event != TriggerEvent::Insert {
        for descendant in hierarchy::inheritance_descendants(catalog, &table.name) {
            affected.insert(descendant.name.clone());
        }
    }
    for relation in affected {
        merge_write(recorded, relation, event, columns);
    }
    Ok(())
}

fn merge_write(recorded: &mut Recorded, relation: String, event: TriggerEvent, columns: &[String]) {
    if event != TriggerEvent::Update || columns.is_empty() {
        recorded.insert(relation, None);
        return;
    }
    recorded
        .entry(relation)
        .and_modify(|existing| {
            if let Some(cols) = existing {
                cols.extend(columns.iter().cloned());
            }
        })
        .or_insert_with(|| Some(columns.iter().cloned().collect()));
}

#[cfg(test)]
mod tests;
