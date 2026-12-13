use super::{ResolvedCallSite, TsFileFacts};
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
        let index = ranges.partition_point(|(_, end, _)| *end <= site.offset);
        let &(start, _, parameter) = ranges.get(index)?;
        (start <= site.offset).then_some(Self::Default(parameter))
    }

    pub(super) fn runs(
        self,
        incoming: &ResolvedCallSite,
        graph: &super::super::DepGraph,
        target: (
            &std::path::Path,
            crate::codebase::dependencies::extract::CallableId,
        ),
    ) -> bool {
        match self {
            Self::Body => true,
            Self::Default(index) => graph.executes_default(incoming, target, index),
        }
    }
}
