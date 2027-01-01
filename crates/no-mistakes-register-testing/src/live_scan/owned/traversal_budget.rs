//! Bound for the parameter-root walk. Distinct forwarded suffixes keep states
//! apart, so a branching and reconverging caller DAG grows exponentially.
use super::super::cause::{function_site, Cause, CauseKind};
use no_mistakes_core::codebase::dependencies::graph::{NodeId, TsFactLookup};

/// Most distinct states one walk may expand before its answer stays unproven.
pub(super) const MAX_TRAVERSAL_STATES: usize = 1024;

/// Exhaustion never proves the scan clean: it names the unproven callers.
pub(super) fn exhausted(
    expanded: usize,
    facts: &dyn TsFactLookup,
    source: &NodeId,
    line: u32,
) -> Option<Cause> {
    if expanded <= MAX_TRAVERSAL_STATES {
        return None;
    }
    let (file, _) = function_site(facts, source);
    Some(Cause::new(CauseKind::CallersNotProven, file, line, ""))
}
