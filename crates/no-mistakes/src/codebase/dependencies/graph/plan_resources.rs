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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codebase::ts_resources::ResourceDiagnosticKind::DynamicPath;

    #[test]
    fn plan_resource_lookup_visits_only_local_and_global_diagnostics() {
        let diagnostic = |file: &str, kind, line| ResourceGraphDiagnostic {
            consumer: file.into(),
            kind,
            line,
            module_closure: false,
        };
        let mut records = vec![
            diagnostic("a", UnreadableHtmlBundle, 1),
            diagnostic("b", DynamicPath, 2),
            diagnostic("b", UnreadableHtmlBundle, 3),
            diagnostic("c", UnreadableHtmlBundle, 4),
        ];
        records.extend((5..105).map(|line| diagnostic("other", DynamicPath, line)));
        records.sort();
        let index = DiagnosticIndex::build(&records);
        let mut visits = 0;
        for file in ["b", "missing", "b"] {
            let actual: Vec<_> = index
                .matching(Path::new(file), |i| {
                    visits += 1;
                    &records[i]
                })
                .collect();
            let expected: Vec<_> = records
                .iter()
                .filter(|d| d.consumer == Path::new(file) || d.kind == UnreadableHtmlBundle)
                .collect();
            assert_eq!(actual, expected);
        }
        assert_eq!(visits, 11);
    }
}
