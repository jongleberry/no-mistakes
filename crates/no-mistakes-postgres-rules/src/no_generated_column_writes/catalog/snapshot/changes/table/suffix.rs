use super::{LiveTable, SqlTableSchemaEvent};
use no_mistakes_postgres_engine::SqlColumnMetadata;
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub(super) struct Suffix<'a>(Vec<(&'a SqlColumnMetadata, bool)>);

impl<'a> Suffix<'a> {
    pub(super) fn collect(events: &[(usize, &'a SqlTableSchemaEvent)]) -> Self {
        let mut active = BTreeMap::new();
        for &(ordinal, event) in events {
            match event {
                SqlTableSchemaEvent::AddColumn {
                    column,
                    if_not_exists,
                    ..
                } => {
                    active
                        .entry(&column.name)
                        .or_insert((ordinal, column, *if_not_exists));
                }
                SqlTableSchemaEvent::DropColumn { columns, .. } => {
                    for name in columns {
                        active.remove(name);
                    }
                }
                _ => {}
            }
        }
        let mut ordered: Vec<_> = active.into_values().collect();
        ordered.sort_unstable_by_key(|(ordinal, _, _)| *ordinal);
        Self(
            ordered
                .into_iter()
                .map(|(_, column, guarded)| (column, guarded))
                .collect(),
        )
    }

    pub(super) fn restore(&self, table: &mut LiveTable<'a>) {
        // Only required additions prove that a column belongs at the end.
        // A guarded addition may have found an existing ordinary column.
        for &(column, guarded) in &self.0 {
            if guarded {
                if !table.columns.iter().any(|c| c.name == column.name) {
                    let mut possible = super::super::super::LiveColumn::from(column);
                    possible.generated_after_guard = Some(std::mem::take(&mut possible.generated));
                    table.columns.push(possible);
                    table.ordered = false;
                }
            } else {
                table.columns.retain(|c| c.name != column.name);
                table.columns.push(column.into());
            }
        }
    }
}
