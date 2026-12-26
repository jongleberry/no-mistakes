use no_mistakes_rule_kernel::finding::RuleFinding;
use std::cmp::Ordering;
use std::path::PathBuf;

pub struct SiteIdentity {
    call_start: u32,
    source_file: Option<PathBuf>,
    row: usize,
    column: usize,
    place: usize,
    /// Excluded from equality and ordering so one shared lock keeps the same
    /// identity whether or not its call contains inserted text.
    in_inserted: bool,
    /// Line and column in the SQL of the reading that has the lock.
    at: (usize, usize),
    /// Whether that reading has another lock with this identity; see
    /// `mark_neighbours`.
    has_neighbour: bool,
}

impl SiteIdentity {
    pub fn local(row: usize, column: usize) -> Self {
        Self::mapped(None, row, column, None, 0)
    }

    pub fn mapped(
        source_file: Option<PathBuf>,
        row: usize,
        column: usize,
        offset: Option<usize>,
        fallback_call: u32,
    ) -> Self {
        let call_start = if source_file.is_some() || offset.is_some() {
            0
        } else {
            fallback_call
        };
        let (row, column) = offset.map_or((row, column), |offset| (0, offset));
        Self {
            call_start,
            source_file,
            row,
            column,
            place: 0,
            in_inserted: false,
            at: (0, 0),
            has_neighbour: false,
        }
    }

    /// Tells locks in inserted text apart; see `places`. The first lock of a
    /// key shares `place = 0` with an uninserted call to the same lock.
    pub fn placed(mut self, place: usize, in_inserted: bool, at: (usize, usize)) -> Self {
        self.place = place.saturating_sub(1);
        self.in_inserted = in_inserted;
        self.at = at;
        self
    }

    /// Marks the locks of one reading that share an identity although they are
    /// at different places in its SQL, as `FOR UPDATE` and `FOR SHARE` in one
    /// constant do. Two readings that lock one place in different strengths
    /// hold one lock each, and stay unmarked.
    pub(super) fn mark_neighbours(reading: &mut [(Self, RuleFinding)]) {
        let mut order: Vec<_> = (0..reading.len()).collect();
        order.sort_by(|&left, &right| reading[left].0.cmp(&reading[right].0));
        let neighbours: Vec<_> = order
            .chunk_by(|&left, &right| reading[left].0 == reading[right].0)
            .filter(|group| {
                let first = reading[group[0]].0.at;
                group.iter().any(|&index| reading[index].0.at != first)
            })
            .flatten()
            .copied()
            .collect();
        for index in neighbours {
            reading[index].0.has_neighbour = true;
        }
    }

    pub fn use_report_file(&mut self, resolve: impl FnOnce() -> PathBuf) {
        self.source_file.get_or_insert_with(resolve);
    }

    pub(super) fn column(&self) -> usize {
        self.column
    }

    pub(super) fn place(&self) -> usize {
        self.place
    }

    pub(super) fn has_neighbour(&self) -> bool {
        self.has_neighbour
    }

    pub fn is_placed(&self) -> bool {
        self.in_inserted || self.place > 0
    }

    fn key(&self) -> (u32, &Option<PathBuf>, usize, usize, usize) {
        (
            self.call_start,
            &self.source_file,
            self.row,
            self.column,
            self.place,
        )
    }
}

impl PartialEq for SiteIdentity {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for SiteIdentity {}

impl PartialOrd for SiteIdentity {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for SiteIdentity {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}
