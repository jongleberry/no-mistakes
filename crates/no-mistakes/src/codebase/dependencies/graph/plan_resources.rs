use super::{DepGraph, ResourceGraphDiagnostic};
use crate::codebase::ts_resources::ResourceDiagnosticKind::UnreadableHtmlBundle;
use crate::fx::FxHashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct DiagnosticIndex {
    by_consumer: FxHashMap<PathBuf, Range<usize>>,
    global: Vec<usize>,
}

impl DiagnosticIndex {
    fn build(records: &[ResourceGraphDiagnostic]) -> Self {
        // Graph construction sorts by consumer first, so each file owns one range.
        let mut index = Self::default();
        let mut start = 0;
        for group in records.chunk_by(|a, b| a.consumer == b.consumer) {
            let end = start + group.len();
            index
                .by_consumer
                .insert(group[0].consumer.clone(), start..end);
            index
                .global
                .extend((start..end).filter(|&i| records[i].kind == UnreadableHtmlBundle));
            start = end;
        }
        index
    }

    fn matching<'a>(
        &'a self,
        consumer: &Path,
        read: impl FnMut(usize) -> &'a ResourceGraphDiagnostic + 'a,
    ) -> impl Iterator<Item = &'a ResourceGraphDiagnostic> {
        let local = self.by_consumer.get(consumer).cloned().unwrap_or_default();
        // Keep the original warning order and emit global gaps inside the range only once.
        let before = self.global.partition_point(|&i| i < local.start);
        let after = self.global.partition_point(|&i| i < local.end);
        self.global[..before]
            .iter()
            .copied()
            .chain(local)
            .chain(self.global[after..].iter().copied())
            .map(read)
    }
}

impl DepGraph {
    pub(crate) fn plan_resource_diagnostics(
        &self,
        consumer: &Path,
    ) -> impl Iterator<Item = &ResourceGraphDiagnostic> {
        self.plan_diagnostics
            .get_or_init(|| DiagnosticIndex::build(self.resource_diagnostics()))
            .matching(consumer, |i| &self.resource_diagnostics()[i])
    }
}

mod reachability;

#[cfg(test)]
mod tests;
