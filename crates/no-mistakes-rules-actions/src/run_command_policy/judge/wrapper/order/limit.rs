use super::count::{Count, Reading};
use super::{Runs, Shell};
use crate::run_command_policy::judge::{Hit, HitKind};
use crate::run_command_policy::options::CompiledWrapper;

/// How many commands a part starts in turn, by reading.
#[derive(Clone, Copy)]
pub(in super::super) struct Counts {
    /// Whatever its conditions decide.
    pub(super) least: usize,
    /// On a path that exists.
    pub(super) certain: usize,
    /// On any path, also one that only looks possible.
    pub(super) possible: usize,
}

impl Counts {
    pub(in super::super) const ONE: Self = Self {
        least: 1,
        certain: 1,
        possible: 1,
    };
}

impl Shell {
    /// Of a script that another shell starts.
    pub(in super::super) fn counts(&self, runs: &Runs) -> Counts {
        let count = |reading| Count::new(self, reading, usize::MAX).nested(runs);
        Counts {
            least: count(Reading::Least),
            certain: count(Reading::Certain),
            possible: count(Reading::Possible),
        }
    }

    /// A hit on the first command over the limit of a step, if it has one.
    pub(in super::super) fn over(&self, runs: &Runs, wrapper: &CompiledWrapper) -> Option<Hit> {
        let max = wrapper.max_per_step.filter(|_| !self.unparsed.get())?;
        let count = |reading, until| Count::new(self, reading, until).total(runs);
        let reading = [Reading::Certain, Reading::Possible]
            .into_iter()
            .find(|reading| count(*reading, usize::MAX) > max)?;
        let lines: Vec<usize> = self.lines.borrow().iter().copied().collect();
        let first = lines.partition_point(|line| count(reading, *line) <= max);
        Some(Hit {
            line: lines.get(first).or(lines.last()).copied().unwrap_or(1),
            kind: HitKind::OverLimit {
                wrapper: wrapper.command.clone(),
                max,
                certain: reading == Reading::Certain,
            },
        })
    }
}
