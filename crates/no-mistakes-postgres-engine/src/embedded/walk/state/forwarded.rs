use crate::fx::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(in crate::embedded::walk) struct ForwardedState {
    pub(in crate::embedded::walk) functions: FxHashMap<String, crate::forwarding::ForwardedSummary>,
    pub(in crate::embedded::walk) inner_calls: FxHashMap<crate::forwarding::Span, String>,
    pub(in crate::embedded::walk) obligation_spans:
        FxHashMap<crate::forwarding::Span, crate::forwarding::Span>,
    pub(in crate::embedded::walk) written: FxHashSet<String>,
    pub(in crate::embedded::walk) external: FxHashSet<String>,
    pub(in crate::embedded::walk) wrappers: FxHashSet<String>,
    pub(in crate::embedded::walk) unproven: FxHashSet<String>,
    /// Forwarded outer call span to SQL and optional bind-array index.
    pub(in crate::embedded::walk) sql_slots:
        FxHashMap<crate::forwarding::Span, (usize, Option<usize>)>,
}

impl ForwardedState {
    /// Outer call span to SQL argument index or the rejected-shape sentinel.
    pub(in crate::embedded::walk) fn sql_index_slots(&self) -> FxHashMap<(u32, u32), usize> {
        self.sql_slots
            .iter()
            .map(|(span, (sql, _))| (*span, *sql))
            .collect()
    }
}

impl From<crate::forwarding::ForwardedFunctions> for ForwardedState {
    fn from(collected: crate::forwarding::ForwardedFunctions) -> Self {
        Self {
            functions: collected.functions,
            inner_calls: collected.inner_calls,
            written: collected.written,
            external: collected.external,
            wrappers: collected.wrappers,
            ..Default::default()
        }
    }
}
