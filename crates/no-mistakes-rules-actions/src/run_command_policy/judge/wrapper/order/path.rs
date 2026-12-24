//! The most wrapped commands that run one after another between two points of a
//! script, with background jobs beside the shell.

/// `0[from][to]`, where 0 is the shell itself and 1 its background jobs. `None`
/// means that no path leads there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Path([[Option<usize>; 2]; 2]);

impl Path {
    pub(super) const NONE: Self = Self([[None; 2]; 2]);
    pub(super) const UNIT: Self = Self([[Some(0), None], [None, Some(0)]]);
    /// The shell goes on when its jobs are done.
    pub(super) const WAIT: Self = Self([[Some(0), None], [Some(0), None]]);
    /// The same, when other jobs may still run.
    pub(super) const WAIT_SOME: Self = Self([[Some(0), None], [Some(0), Some(0)]]);

    pub(super) fn commands(count: usize) -> Self {
        Self([[Some(count), None], [None, Some(0)]])
    }

    pub(super) fn is_none(self) -> bool {
        self == Self::NONE
    }

    /// The most commands in a row, in the shell or in a job.
    pub(super) fn total(self) -> usize {
        self.0[0].into_iter().flatten().max().unwrap_or(0)
    }

    pub(super) fn then(self, next: Self) -> Self {
        let through = |from: usize, to: usize| {
            let by = |mid: usize| Some(self.0[from][mid]?.saturating_add(next.0[mid][to]?));
            by(0).max(by(1))
        };
        Self([
            [through(0, 0), through(0, 1)],
            [through(1, 0), through(1, 1)],
        ])
    }

    fn each(
        self,
        other: Self,
        pick: impl Fn(Option<usize>, Option<usize>) -> Option<usize>,
    ) -> Self {
        let mut cells = self.0;
        for (from, row) in cells.iter_mut().enumerate() {
            for (to, cell) in row.iter_mut().enumerate() {
                *cell = pick(*cell, other.0[from][to]);
            }
        }
        Self(cells)
    }

    pub(super) fn most(self, other: Self) -> Self {
        self.each(other, Option::max)
    }

    pub(super) fn least(self, other: Self) -> Self {
        self.each(other, Option::min)
    }

    /// Any number of rounds. What still grows after four grows without an end.
    pub(super) fn repeated(self) -> Self {
        let two = |path: Self| path.then(path);
        let four = two(two(self.most(Self::UNIT)));
        two(four).each(
            four,
            |more, less| {
                if more > less {
                    Some(usize::MAX)
                } else {
                    less
                }
            },
        )
    }

    /// In a subshell, which neither waits for this shell's jobs nor leaves it
    /// its own. `jobs` keeps the ones it leaves running.
    pub(super) fn apart(self, jobs: bool) -> Self {
        let left = self.0[0][1].filter(|_| jobs);
        Self([[self.0[0][0], left], [None, Some(0)]])
    }

    pub(super) fn in_background(self) -> Self {
        Self([[Some(0), Some(self.total())], [None, Some(0)]])
    }

    /// At the same time as `other`, for as long as this path exists.
    pub(super) fn beside(mut self, other: Self) -> Self {
        if let Some(count) = &mut self.0[0][0] {
            *count = (*count).max(other.0[0][0].unwrap_or(0));
        }
        self
    }
}
