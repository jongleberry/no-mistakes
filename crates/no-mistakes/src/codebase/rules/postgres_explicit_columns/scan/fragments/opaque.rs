use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlFragmentAssembly};

/// Whether an unrecoverable `append` (an `Opaque` marker the extractor left in
/// the piece list) may change what the joined text means. Wherever it sits it can
/// add columns, tables, aliases or a predicate on the LATERAL alias (`c IS NOT
/// NULL` needs the whole row), so any marker stops narrowing and each piece is
/// judged alone, as on `main`. See the rule doc, "Split statements".
pub(super) fn blocks_narrowing(fragments: &[CallSqlFragment]) -> bool {
    fragments
        .iter()
        .any(|f| f.assembly == CallSqlFragmentAssembly::Opaque)
}
