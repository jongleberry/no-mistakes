use super::{keys, CatalogColumn, CatalogTable, RequiredColumn};
use crate::table_shape::compile::TriggerNeed;
use no_mistakes_postgres_engine::{CatalogTrigger, TriggerEvent};

pub(super) fn column_scalar_properties_match(
    column: &CatalogColumn,
    required: &RequiredColumn,
) -> bool {
    if required
        .data_type
        .as_ref()
        .is_some_and(|expected| !column.data_type.eq_ignore_ascii_case(expected))
    {
        return false;
    }
    if required
        .nullable
        .is_some_and(|nullable| column.nullable != nullable)
    {
        return false;
    }
    true
}

pub(super) fn column_properties_match(
    table: &CatalogTable,
    column: &CatalogColumn,
    required: &RequiredColumn,
) -> bool {
    if !column_scalar_properties_match(column, required) {
        return false;
    }
    match required.foreign_key {
        Some(true) => keys::sole_keys(table, &column.name)
            .into_iter()
            .any(|key| keys::foreign_key_ok(key, required)),
        Some(false) => keys::sole_keys(table, &column.name).is_empty(),
        None => true,
    }
}

pub(super) fn trigger_covers(existing: &CatalogTrigger, trigger: &TriggerNeed) -> bool {
    existing.when.is_none()
        && existing.matches(
            &trigger.function,
            trigger.timing,
            &trigger.events,
            trigger.for_each_row,
        )
        && (!trigger.events.contains(&TriggerEvent::Update) || existing.update_columns.is_empty())
}
