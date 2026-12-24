use super::count::Count;
use super::{Runs, Shell};
use crate::run_command_policy::judge::{Hit, HitKind};
use crate::run_command_policy::options::CompiledWrapper;

impl Shell {
    /// A hit on the first command over the limit of a step, if it has one.
    pub(in super::super) fn over(&self, runs: &Runs, wrapper: &CompiledWrapper) -> Option<Hit> {
        let max = wrapper.max_per_step.filter(|_| !self.unparsed.get())?;
        let count = |possible, until| Count::new(self, possible, until).total(runs);
        let possible = [false, true]
            .into_iter()
            .find(|possible| count(*possible, usize::MAX) > max)?;
        let lines: Vec<usize> = self.lines.borrow().iter().copied().collect();
        let first = lines.partition_point(|line| count(possible, *line) <= max);
        Some(Hit {
            line: lines.get(first).or(lines.last()).copied().unwrap_or(1),
            kind: HitKind::OverLimit {
                wrapper: wrapper.command.clone(),
                max,
                certain: !possible,
            },
        })
    }
}
