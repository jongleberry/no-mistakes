use super::{ResolvedCallSite, TsFileFacts};
use no_mistakes_core::codebase::dependencies::graph::DefaultRun;
// Each incoming call reaches the body, but only some reach a given default.
// Keep the two separate even when several callers share a target.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Entry {
    Body,
    Default(usize),
}

impl Entry {
    pub(super) fn at(site: &ResolvedCallSite, ts: &TsFileFacts) -> Option<Self> {
        if !site.in_conditional_parameters(ts) {
            return Some(Self::Body);
        }
        let ranges = ts
            .value_flow
            .callbacks
            .initializer_ranges
            .get(&site.caller_id?)?;
        let index = ranges.partition_point(|range| range.span.end <= site.offset);
        let start = ranges.get(index)?.span.start;
        (start <= site.offset).then_some(Self::Default(index))
    }

    pub(super) fn runs(
        self,
        incoming: &ResolvedCallSite,
        graph: &super::super::DepGraph,
        target: (
            &std::path::Path,
            no_mistakes_core::codebase::dependencies::extract::CallableId,
        ),
    ) -> DefaultRun {
        match self {
            Self::Body => DefaultRun::Proven,
            Self::Default(index) => graph.default_execution(incoming, target, index),
        }
    }
}
