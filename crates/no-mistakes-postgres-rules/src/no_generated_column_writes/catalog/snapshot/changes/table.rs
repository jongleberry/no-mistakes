use super::LiveTable;
mod suffix;
use no_mistakes_postgres_engine::SqlTableSchemaEvent;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct TableChanges<'a> {
    suffix: suffix::Suffix<'a>,
    events: Vec<(usize, &'a SqlTableSchemaEvent)>,
    pub(super) recreated: bool,
    pub(super) moved_here: bool,
    added: BTreeMap<&'a str, Addition>,
    pub(super) table_dropped: bool,
    // Whether the first drop could remove a column that predates the migrations.
    first_drop: BTreeMap<&'a str, bool>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Addition {
    Appended,
    Required,
    GuardedOrdinary,
    GuardedGenerated,
}

impl<'a> TableChanges<'a> {
    pub(super) fn push(&mut self, ordinal: usize, event: &'a SqlTableSchemaEvent) {
        self.events.push((ordinal, event));
        self.record(event, false);
    }

    pub(super) fn with_alias(&self, alias: &Self, unique: bool) -> Self {
        let exact = self.events.iter().map(|&(n, event)| (n, event, true));
        let bare = alias.events.iter().map(|&(n, event)| (n, event, false));
        let mut events: Vec<_> = exact.chain(bare).collect();
        events.sort_unstable_by_key(|(ordinal, _, _)| *ordinal);
        let mut changes = Self {
            suffix: self.suffix.clone(),
            ..Default::default()
        };
        for (ordinal, event, qualified) in events {
            // A qualified drop ends the old lifetime even if a later bare
            // addition could refer to several schemas.
            if qualified || unique {
                changes.push(ordinal, event);
            } else if let SqlTableSchemaEvent::AddColumn {
                column,
                table_if_exists: true,
                ..
            } = event
            {
                if changes.first_drop.contains_key(column.name.as_str()) {
                    // The final definition can belong to the new lifetime.
                    // A possible replacement cannot prove the old definition.
                    changes.record(event, true);
                }
            }
        }
        changes
    }

    fn record(&mut self, event: &'a SqlTableSchemaEvent, ambiguous_add: bool) {
        if self.table_dropped && !matches!(event, SqlTableSchemaEvent::Create { .. }) {
            return;
        }
        match event {
            SqlTableSchemaEvent::SetSchema { .. } => {}
            SqlTableSchemaEvent::AddColumn {
                column,
                if_not_exists,
                ..
            } => {
                if *if_not_exists || ambiguous_add {
                    let addition = if column.is_generated {
                        Addition::GuardedGenerated
                    } else {
                        Addition::GuardedOrdinary
                    };
                    self.added.entry(&column.name).or_insert(addition);
                } else {
                    self.added.insert(&column.name, Addition::Required);
                }
            }
            SqlTableSchemaEvent::DropColumn {
                columns, cascade, ..
            } => {
                // Only the still-active, proven additions can establish a cascade.
                let live = self
                    .suffix
                    .definitions()
                    .filter(|col| self.added.get(col.name.as_str()) == Some(&Addition::Appended));
                let removed = no_mistakes_postgres_engine::generated_replay::removed_columns(
                    columns,
                    *cascade,
                    live.map(|col| (col.name.as_str(), col.generated_source_columns.as_slice())),
                );
                let names =
                    columns
                        .iter()
                        .map(String::as_str)
                        .chain(self.suffix.required().filter(|name| {
                            removed.contains(*name) && !columns.iter().any(|c| c == name)
                        }));
                for name in names {
                    let may_predate = !matches!(
                        self.added.remove(name),
                        Some(Addition::Required | Addition::Appended)
                    );
                    self.first_drop.entry(name).or_insert(may_predate);
                }
            }
            SqlTableSchemaEvent::Create { .. } => {
                self.recreated = true;
                self.table_dropped = false;
            }
            SqlTableSchemaEvent::Drop { .. } => self.table_dropped = true,
        }
    }

    // An addition before a deferred move is already present at activation.
    // Its later removal cannot obscure the pre-existing positional prefix.
    pub(super) fn at_move(&mut self) {
        self.suffix = suffix::Suffix::collect(&self.events);
        self.events.clear();
        self.first_drop.clear();
        self.added = self
            .suffix
            .required()
            .map(|name| (name, Addition::Appended))
            .collect();
    }

    pub(super) fn restore(&self, table: &mut LiveTable<'a>) -> bool {
        if self.recreated {
            return false;
        }
        if let Some(order) = table.catalog_order.as_mut() {
            let map = std::sync::Arc::make_mut(order);
            for name in self.first_drop.keys() {
                map.remove(name);
            }
        }
        for (&name, &may_predate) in &self.first_drop {
            if may_predate {
                table.unreplayed_drops.entry(name).or_default();
            }
        }
        table.columns.retain_mut(|column| {
            let Some(addition) = self.added.get(column.name) else {
                return true;
            };
            if *addition == Addition::Appended {
                return true;
            }
            let first_drop = self.first_drop.get(column.name);
            if *addition == Addition::Required || first_drop.is_some() {
                if let Some(pending) = table.unreplayed_drops.get_mut(column.name) {
                    *pending |= first_drop == Some(&true)
                        && *addition == Addition::GuardedGenerated
                        && column.generated;
                }
                return false;
            }
            if column.generated_after_guard.is_none()
                && !(column.generated && *addition == Addition::GuardedOrdinary)
            {
                column.generated_after_guard = Some(std::mem::take(&mut column.generated));
            }
            true
        });
        self.suffix.restore(table);
        true
    }
}
