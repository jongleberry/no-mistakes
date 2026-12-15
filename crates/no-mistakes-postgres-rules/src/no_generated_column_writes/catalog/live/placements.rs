use super::{replay, LiveColumn, LiveTable};
use no_mistakes_postgres_sql::idents::relation_suffix_key;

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
            self.placements
                .entry(key.to_owned())
                .or_insert_with(|| self.columns.clone());
        }
    }

    pub(super) fn drop_at_placement(&mut self, key: &str, names: &[String], cascade: bool) {
        self.start_placement(key);
        let bare = relation_suffix_key(key);
        for (source, columns) in &mut self.placements {
            if bare == key || source == key {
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
            if source != key && relation_suffix_key(key) != key {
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
            // Old schema names no longer identify a branch after a bare move.
            // Withhold the order instead of selecting the destination by name.
            self.placements.clear();
            self.ordered = false;
            self.complete = false;
        } else {
            self.select_placement(key);
        }
    }

    pub(super) fn select_placement(&mut self, key: &str) {
        if self.placements.is_empty() || relation_suffix_key(key) == key {
            return;
        }
        if let Some(columns) = self.placements.remove(key) {
            self.columns = columns;
        }
        self.placements.clear();
        self.guarded_drop = self.possibly_dropped;
    }
}
