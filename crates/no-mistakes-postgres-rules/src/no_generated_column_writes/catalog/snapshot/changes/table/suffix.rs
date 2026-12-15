use super::{LiveTable, SqlTableSchemaEvent};
use no_mistakes_postgres_engine::generated_replay::removed_columns;
use no_mistakes_postgres_engine::SqlColumnMetadata;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Default)]
pub(super) struct Suffix<'a>(Vec<(&'a SqlColumnMetadata, bool)>);

impl<'a> Suffix<'a> {
    pub(super) fn collect(events: &[(usize, &'a SqlTableSchemaEvent)]) -> Self {
        let mut active = BTreeMap::new();
        let mut absent = BTreeSet::new();
        for &(ordinal, event) in events {
            match event {
                SqlTableSchemaEvent::AddColumn {
                    column,
                    if_not_exists,
                    ..
                } => {
                    let guarded = !absent.remove(&column.name) && *if_not_exists;
                    active
                        .entry(column.name.as_str())
                        .or_insert((ordinal, column, guarded));
                }
                SqlTableSchemaEvent::DropColumn {
                    columns, cascade, ..
                } => {
                    let removed = removed_columns(
                        columns,
                        *cascade,
                        active
                            .values()
                            .filter(|(_, _, guarded)| !guarded)
                            .map(|(_, col, _)| {
                                (col.name.as_str(), col.generated_source_columns.as_slice())
                            }),
                    );
                    for name in removed {
                        active.remove(name.as_str());
                        absent.insert(name);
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

    pub(super) fn definitions(&self) -> impl Iterator<Item = &'a SqlColumnMetadata> + Clone + '_ {
        self.0
            .iter()
            .filter(|(_, guarded)| !*guarded)
            .map(|(column, _)| *column)
    }

    pub(super) fn required(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.definitions().map(|column| column.name.as_str())
    }

    pub(super) fn restore(&self, table: &mut LiveTable<'a>) {
        // Surviving catalog columns already have the correct relative order.
        // Restore only missing additions, before their next surviving sibling.
        let mut next = table.columns.len();
        for &(column, guarded) in self.0.iter().rev() {
            if let Some(slot) = table.columns.iter().position(|c| c.name == column.name) {
                next = slot;
                continue;
            }
            let mut restored = super::super::super::LiveColumn::from(column);
            if guarded {
                restored.generated_after_guard = Some(std::mem::take(&mut restored.generated));
                table.ordered = false;
            }
            table.columns.insert(next, restored);
        }
    }
}
