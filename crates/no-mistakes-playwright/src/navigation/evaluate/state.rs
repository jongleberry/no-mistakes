use super::values::{Cell, FileId, Receiver, TextId, Value, Values};
use super::{Evaluator, Memo};
use crate::navigation::ir::{Expr, ExprId, FileNavigation, List};
use rustc_hash::FxHasher;
use std::hash::{Hash, Hasher};

pub(super) fn entry_range(list: &[(u32, u32)], owner: u32) -> std::ops::Range<usize> {
    let start = list.partition_point(|(id, _)| *id < owner);
    let len = list[start..].partition_point(|(id, _)| *id == owner);
    start..start + len
}

/// One bit for each group of cells. A result is computed again only when a cell
/// of a group it read has changed.
pub(super) type Dependencies = u128;

/// The evaluator's id of [`Text::ANY_MEMBER`].
pub(super) const ANY_MEMBER: TextId = 0;
/// Marks a text or a result that has no place yet.
pub(super) const MISSING: u32 = u32::MAX;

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
    pub(super) round: usize,
    computing: bool,
    /// The computation asked for its own result.
    recursive: bool,
    read: Dependencies,
    values: Values,
}

impl Evaluator<'_> {
    pub(super) fn facts(&self, file: FileId) -> &FileNavigation {
        &self.files[file as usize].facts
    }

    pub(super) fn start_round(&mut self) {
        let prev = *self.changes.last().unwrap_or(&0);
        for mask in &mut self.suffix_changes {
            *mask |= prev;
        }
        self.changes.push(0);
        self.suffix_changes.push(0);
    }

    #[inline]
    pub(super) fn unchanged_since(&self, entry_round: usize, read: Dependencies) -> bool {
        let round = self.changes.len() - 1;
        entry_round == round
            || (entry_round != 0
                && ((self.suffix_changes[entry_round] | self.changes[round]) & read) == 0)
    }

    pub(super) fn expression(&self, file: FileId, id: ExprId) -> Expr {
        self.facts(file).expressions[id as usize]
    }

    pub(super) fn list(&self, file: FileId, list: List) -> &[ExprId] {
        self.facts(file).list(list)
    }

    /// Where the result of `key` is stored.
    fn result(&mut self, key: Memo) -> usize {
        let place = match key {
            Memo::Expression((file, id)) => &mut self.files[file as usize].results[id as usize],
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

    fn change(&mut self, group: Dependencies) {
        if let Some(changes) = self.changes.last_mut() {
            *changes |= group;
        }
    }

    pub(super) fn cell(&mut self, cell: Cell) -> Values {
        self.read |= group(cell);
        self.cells.get(&cell).cloned().unwrap_or_default()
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

    /// Compute a result at most once in a round, and only when something it read
    /// has changed. Code that depends on itself sees the previous result.
    pub(super) fn memoized(
        &mut self,
        key: Memo,
        compute: impl FnOnce(&mut Self) -> Values,
    ) -> Values {
        let round = self.changes.len() - 1;
        let place = self.result(key);
        let (entry_round, entry_read, entry_computing) = {
            let entry = &self.results[place];
            (entry.round, entry.read, entry.computing)
        };
        if entry_computing {
            let entry = &mut self.results[place];
            entry.recursive = true;
            self.read |= CYCLE;
            return entry.values.clone();
        }
        if self.unchanged_since(entry_round, entry_read) {
            let entry = &mut self.results[place];
            entry.round = round;
            self.read |= entry.read;
            return entry.values.clone();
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
        let values = entry.values.clone();
        if grew && entry.recursive {
            self.change(CYCLE);
        }
        values
    }
}
