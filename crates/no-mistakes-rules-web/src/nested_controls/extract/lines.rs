//! Byte offsets become line numbers once a file is fully read.

use super::facts::FileControls;
use super::props::Location;
use super::Collector;

impl Collector<'_, '_, '_> {
    /// Turn byte offsets into line numbers.
    pub(super) fn finish(mut self, source: &str) -> FileControls {
        let newlines = memchr::memchr_iter(b'\n', source.as_bytes()).collect::<Vec<_>>();
        let line = |offset: usize| newlines.partition_point(|newline| *newline < offset) + 1;
        // Two branches of one expression give one finding; defaults may arrive out of order.
        self.matches.sort_by_key(|(offset, _, _)| *offset);
        self.matches
            .dedup_by(|next, last| next.0 == last.0 && next.1 == last.1 && next.2 == last.2);
        self.facts.locations = self
            .matches
            .into_iter()
            .map(|(offset, kind, mode)| Location {
                line: line(offset as usize),
                kind,
                mode,
            })
            .collect();
        for (offset, _, _) in &mut self.facts.rendered {
            *offset = line(*offset);
        }
        for found in &mut self.facts.uses {
            for (offset, _) in &mut found.items {
                *offset = line(*offset);
            }
        }
        for component in self.facts.components.values_mut() {
            for offset in &mut component.unfollowed {
                *offset = line(*offset);
            }
        }
        for load in &mut self.facts.dynamic_loads {
            load.line = line(load.line);
        }
        self.facts
    }
}
