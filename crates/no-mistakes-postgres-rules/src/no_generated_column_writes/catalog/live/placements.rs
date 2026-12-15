use super::{replay, LiveColumn, LiveTable};
use no_mistakes_postgres_sql::idents::relation_suffix_key;

#[derive(PartialEq, Eq, PartialOrd, Ord, Clone)]
pub(in super::super) enum Placement {
    Source(String),
    Moved(usize),
}

impl<'a> LiveTable<'a> {
    // A guarded, qualified drop can affect one placement of an ordered
    // CREATE. Keep that branch separate until a later ALTER proves the owner.
    fn start_placement(&mut self, key: &str) {
        let bare = relation_suffix_key(key);
        if bare != key
            && self
                .identity
                .ordered_path()
                .is_some_and(|path| path.iter().any(|schema| key == format!("{schema}.{bare}")))
        {
            for schema in self.identity.ordered_path().unwrap_or_default() {
                self.placements
                    .entry(Placement::Source(format!("{schema}.{bare}")))
                    .or_insert_with(|| self.columns.clone());
            }
        }
    }

    pub(super) fn drop_at_placement(&mut self, key: &str, names: &[String], cascade: bool) {
        self.start_placement(key);
        let bare = relation_suffix_key(key);
        for (source, columns) in &mut self.placements {
            if bare == key || !matches!(source, Placement::Source(name) if name != key) {
                let removed = replay::removed_columns(
                    names,
                    cascade,
                    columns
                        .iter()
                        .map(|col| (col.name, col.generated_sources.as_ref())),
                );
                columns.retain(|col| !removed.contains(col.name));
            }
        }
    }

    pub(super) fn add_to_placements(&mut self, key: &str, column: &LiveColumn<'a>, guarded: bool) {
        self.start_placement(key);
        for (source, columns) in &mut self.placements {
            if matches!(source, Placement::Source(name) if name != key)
                && relation_suffix_key(key) != key
            {
                continue;
            }
            if let Some(prior) = columns.iter_mut().find(|c| c.name == column.name) {
                if !guarded {
                    *prior = column.clone();
                }
            } else {
                columns.push(column.clone());
            }
        }
    }

    pub(super) fn moved_from(&mut self, key: &str) {
        if relation_suffix_key(key) == key && !self.placements.is_empty() {
            // Keep alternative layouts, but a later qualified ALTER names
            // the destination and cannot select an old source by its name.
            self.placements = std::mem::take(&mut self.placements)
                .into_values()
                .enumerate()
                .map(|(i, columns)| (Placement::Moved(i), columns))
                .collect();
            self.reconcile_move();
        } else {
            self.select_placement(key);
        }
    }

    pub(super) fn moved_layouts(&self) -> bool {
        matches!(self.placements.keys().next(), Some(Placement::Moved(_)))
    }

    pub(super) fn reconcile_move(&mut self) {
        if !self.moved_layouts() {
            return;
        }
        let mut layouts = self.placements.values();
        let first = layouts.next().expect("moved layouts");
        if layouts.all(|layout| layout == first) {
            self.columns.clone_from(first);
            self.guarded_drop = self.possibly_dropped;
            self.placements.clear();
        } else {
            self.complete = false;
            self.columns.retain(|col| {
                self.placements
                    .values()
                    .any(|v| v.iter().any(|c| c.name == col.name))
            });
        }
    }

    pub(crate) fn uncertain_positions(&self) -> Option<Vec<usize>> {
        if !self.moved_layouts() {
            return None;
        }
        let prefix = self.column_order()?.len();
        Some(
            self.placements
                .values()
                .flat_map(|layout| {
                    layout
                        .iter()
                        .enumerate()
                        .skip(prefix)
                        .filter_map(|(i, c)| c.generated.then_some(i))
                })
                .collect(),
        )
    }

    pub(in super::super) fn column_order(&self) -> Option<Vec<String>> {
        if !self.has_known_order() {
            return None;
        }
        // After a bare move the old schema cannot disambiguate the layout.
        // A guarded append leaves all earlier positions intact.
        let mut prefix = self.columns.as_slice();
        if self.moved_layouts() {
            for layout in self.placements.values() {
                let count = prefix
                    .iter()
                    .zip(layout)
                    .take_while(|(a, b)| a == b)
                    .count();
                prefix = &prefix[..count];
            }
        }
        Some(prefix.iter().map(|c| c.name.to_owned()).collect())
    }

    pub(super) fn select_placement(&mut self, key: &str) {
        if self.moved_layouts() || self.placements.is_empty() || relation_suffix_key(key) == key {
            return;
        }
        if let Some(columns) = self.placements.remove(&Placement::Source(key.to_owned())) {
            self.columns = columns;
        }
        self.placements.clear();
        self.guarded_drop = self.possibly_dropped;
    }
}
