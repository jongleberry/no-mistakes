use super::values::{Cell, Receiver, TextId, Value, Values};
use super::{Evaluator, Memo};
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};

pub(super) use super::access::MISSING;

/// One bit for each group of cells. A result is computed again only when a cell
/// of a group it read has changed.
pub(super) type Dependencies = u128;

/// The evaluator's id of `Text::ANY_MEMBER`.
pub(super) const ANY_MEMBER: TextId = 0;
/// Larger files use sparse maps instead of dense per-spec tables.
pub(super) const DENSE_LIMIT: usize = 64;

/// Read by a result that depends on itself.
const CYCLE: Dependencies = 1 << 127;
/// Read by a result that depends on what the evaluator may assume.
const ASSUMPTIONS: Dependencies = 1 << 126;

fn group(key: impl Hash) -> Dependencies {
    let mut hasher = FxHasher::default();
    key.hash(&mut hasher);
    1 << (hasher.finish() % 126)
}

#[derive(Clone, Default)]
pub(super) struct Entry {
    /// The round that computed or checked the values.
    round: usize,
    computing: bool,
    /// The computation asked for its own result.
    recursive: bool,
    read: Dependencies,
    values: Values,
}

impl Evaluator<'_> {
    /// Where the result of `key` is stored.
    fn result(&mut self, key: Memo) -> usize {
        let place = match key {
            Memo::Expression((file, id)) if !self.files[file as usize].results.is_empty() => {
                &mut self.files[file as usize].results[id as usize]
            }
            key => self.memo.entry(key).or_insert(MISSING),
        };
        if *place == MISSING {
            *place = self.results.len() as u32;
            self.results.push(Entry::default());
        }
        *place as usize
    }

    /// Whether some of these values can come from code the analysis cannot see.
    pub(super) fn is_open(&mut self, values: &Values) -> bool {
        values.contains(Value::Unknown) || (values.is_empty() && self.assumes_unknown())
    }

    pub(super) fn assumes_unknown(&mut self) -> bool {
        self.read |= ASSUMPTIONS;
        self.assume_unknown
    }

    pub(super) fn uses_types(&mut self) -> bool {
        self.read |= ASSUMPTIONS;
        self.use_types
    }

    /// Settle again after an assumption changed. Most specs have no result that
    /// depends on one.
    pub(super) fn settle_assumptions(&mut self) {
        if self
            .results
            .iter()
            .any(|entry| entry.read & ASSUMPTIONS != 0)
        {
            self.change(ASSUMPTIONS);
            self.settle();
        }
    }

    pub(super) fn propagate_changes(&mut self) {
        let current = self.changes.len() - 1;
        let delta = self.changes[current];
        if delta != 0 {
            for slot in &mut self.changed_since[..=current] {
                *slot |= delta;
            }
        }
    }

    pub(super) fn dependencies_changed(&self, since_round: usize, read: Dependencies) -> bool {
        let current = self.changes.len() - 1;
        ((self.changed_since[since_round] | self.changes[current]) & read) != 0
    }

    fn change(&mut self, group: Dependencies) {
        if let Some(changes) = self.changes.last_mut() {
            *changes |= group;
        }
    }

    pub(super) fn cell(&mut self, cell: Cell) -> Values {
        self.read |= group(cell);
        self.cells.get(&cell).cloned().unwrap_or_default()
    }

    /// A write can exist even when its right-hand side has no known values.
    pub(super) fn has_field_write(&mut self, receiver: Receiver, name: TextId) -> bool {
        self.read |= group(receiver);
        self.cells.contains_key(&Cell::Field(receiver, name))
            || self.cells.contains_key(&Cell::Field(receiver, ANY_MEMBER))
    }

    /// The names written on an object, a class or an instance.
    pub(super) fn field_names(&mut self, receiver: Receiver) -> Vec<TextId> {
        self.read |= group(receiver);
        self.fields.get(&receiver).cloned().unwrap_or_default()
    }

    pub(super) fn add(&mut self, cell: Cell, values: &Values) {
        if let Cell::Field(receiver, name) = cell {
            if !self.cells.contains_key(&cell) {
                self.fields.entry(receiver).or_default().push(name);
                self.change(group(receiver));
            }
        }
        if self.cells.entry(cell).or_default().extend(values) {
            self.change(group(cell));
        }
    }

    pub(super) fn memoized(
        &mut self,
        key: Memo,
        compute: impl FnOnce(&mut Self) -> Values,
    ) -> Values {
        self.memoized_inner(key, compute, true)
            .expect("value requested")
    }

    pub(super) fn memoized_discard(
        &mut self,
        key: Memo,
        compute: impl FnOnce(&mut Self) -> Values,
    ) {
        self.memoized_inner(key, compute, false);
    }

    fn memoized_inner(
        &mut self,
        key: Memo,
        compute: impl FnOnce(&mut Self) -> Values,
        return_value: bool,
    ) -> Option<Values> {
        let round = self.changes.len() - 1;
        let place = self.result(key);
        let (entry_round, entry_read) = {
            let entry = &mut self.results[place];
            if entry.computing {
                entry.recursive = true;
                self.read |= CYCLE;
                return return_value.then(|| entry.values.clone());
            }
            (entry.round, entry.read)
        };
        let unchanged = entry_round == round
            || (entry_round != 0 && !self.dependencies_changed(entry_round, entry_read));
        if unchanged {
            let entry = &mut self.results[place];
            entry.round = round;
            self.read |= entry.read;
            return return_value.then(|| entry.values.clone());
        }
        self.results[place].computing = true;
        let outer = std::mem::take(&mut self.read);
        let computed = compute(self);
        let read = std::mem::replace(&mut self.read, outer);
        self.read |= read;
        let entry = &mut self.results[place];
        entry.computing = false;
        entry.round = round;
        entry.read = read;
        let grew = entry.values.extend(&computed);
        let values = return_value.then(|| entry.values.clone());
        if grew && entry.recursive {
            self.change(CYCLE);
        }
        values
    }
}
