use super::{Runs, Shell};
use std::collections::BTreeMap;

impl Shell {
    /// The most wrapped commands that one run starts in turn. A loop counts as
    /// more than any limit.
    pub(in super::super) fn count(&self, runs: &Runs) -> usize {
        self.count_with(runs, &mut BTreeMap::new())
    }

    /// `known` holds the functions already counted. One that calls itself has
    /// none there yet, so the inner call adds nothing.
    fn count_with(&self, runs: &Runs, known: &mut BTreeMap<String, usize>) -> usize {
        match runs {
            Runs::Wrapped(count, _) => *count,
            Runs::Call(name, _) => {
                if let Some(count) = known.get(name) {
                    return *count;
                }
                known.insert(name.clone(), 0);
                let bodies = self.bodies.borrow();
                let count = bodies.get(name).map_or(0, |bodies| {
                    let counts = bodies.iter().map(|body| self.count_with(body, known));
                    counts.max().unwrap_or(0)
                });
                known.insert(name.clone(), count);
                count
            }
            Runs::Repeated(body) if self.count_with(body, known) == 0 => 0,
            Runs::Repeated(_) => usize::MAX,
            Runs::InTurn(parts) => parts.iter().fold(0, |total, part| {
                total.saturating_add(self.count_with(part, known))
            }),
            Runs::Longest(parts) => {
                let counts = parts.iter().map(|part| self.count_with(part, known));
                counts.max().unwrap_or(0)
            }
        }
    }

    /// The line of the first wrapped command after `max` others, if any.
    pub(in super::super) fn after(&self, runs: &Runs, max: usize) -> Option<usize> {
        if self.count(runs) <= max {
            return None;
        }
        match runs {
            Runs::Wrapped(_, line) | Runs::Call(_, line) => Some(*line),
            Runs::Repeated(body) => self.after(body, 0),
            Runs::InTurn(parts) => {
                let mut left = max;
                parts.iter().find_map(|part| {
                    let found = self.after(part, left);
                    left = left.saturating_sub(self.count(part));
                    found
                })
            }
            Runs::Longest(parts) => parts.iter().find_map(|part| self.after(part, max)),
        }
    }
}
