use super::Catalog;
use no_mistakes_postgres_sql::statement_facts::{SqlTriggerEvent, SqlTriggerFact};

pub(super) fn written_columns(trigger: &SqlTriggerFact, catalog: &Catalog<'_>) -> Vec<String> {
    if let Some((_, columns)) = catalog
        .trigger_writes
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(&trigger.function))
    {
        return columns.clone();
    }
    trigger
        .events
        .iter()
        .filter_map(|event| match event {
            SqlTriggerEvent::Update { columns } if !columns.is_empty() => Some(columns.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

pub(super) fn fires_insert(trigger: &SqlTriggerFact) -> bool {
    trigger
        .events
        .iter()
        .any(|event| matches!(event, SqlTriggerEvent::Insert))
}

pub(super) fn has_update_event(trigger: &SqlTriggerFact) -> bool {
    trigger
        .events
        .iter()
        .any(|event| matches!(event, SqlTriggerEvent::Update { .. }))
}

pub(super) fn fires_update(trigger: &SqlTriggerFact, assigned: &[String]) -> bool {
    trigger.events.iter().any(|event| match event {
        SqlTriggerEvent::Update { columns } if columns.is_empty() => true,
        SqlTriggerEvent::Update { columns } => columns.iter().any(|column| {
            assigned
                .iter()
                .any(|assigned| assigned.eq_ignore_ascii_case(column))
        }),
        _ => false,
    })
}
