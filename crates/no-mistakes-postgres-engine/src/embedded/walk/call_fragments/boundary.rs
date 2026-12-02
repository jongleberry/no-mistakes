use super::trace::{extend_prefix, BuilderTrace};
use crate::embedded::{CallSqlFragment, CallSqlFragmentAssembly, CallSqlPrefixEnd};

pub(super) fn update(trace: &mut BuilderTrace, added: &mut [CallSqlFragment], straight_line: bool) {
    if trace.opaque_end {
        mark_unknown(added);
    }
    if added
        .iter()
        .any(|fragment| fragment.assembly == CallSqlFragmentAssembly::Opaque)
    {
        trace.opaque_end = true;
    } else if straight_line
        && added
            .iter()
            .any(|fragment| fragment.assembly != CallSqlFragmentAssembly::TrailingPiece)
    {
        trace.opaque_end = false;
    }
    extend_prefix(trace, added, straight_line);
}

pub(super) fn mark_unknown(fragments: &mut [CallSqlFragment]) {
    for fragment in fragments {
        if fragment.preceding_tokens.is_none() {
            fragment.preceding_tokens = fragment
                .context_sql
                .as_deref()
                .map(CallSqlPrefixEnd::from_sql)
                .map(CallSqlPrefixEnd::without_boundary);
        }
    }
}
