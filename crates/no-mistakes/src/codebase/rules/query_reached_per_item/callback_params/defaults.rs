use super::{
    usable_ts, CheckFactMap, PerItemParamIndex, ResolvedCallSite, TsFileFacts, ValueExpression,
};
use crate::codebase::dependencies::extract::InvocationKind;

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
        facts: &CheckFactMap,
        shared: &PerItemParamIndex,
    ) -> bool {
        let Self::Default(index) = self else {
            return true;
        };
        if !matches!(
            incoming.invocation,
            InvocationKind::Call | InvocationKind::Construct
        ) {
            return false;
        }
        usable_ts(facts, &incoming.file)
            .and_then(|ts| {
                shared.call_at(&incoming.file, ts, incoming.offset, &incoming.source_callee)
            })
            .is_some_and(|call| {
                !call.bound
                    && call.spread_at.is_none_or(|first| index < first)
                    && matches!(
                        call.arguments.get(index),
                        None | Some(ValueExpression::Undefined)
                    )
            })
    }
}
