use super::super::fragment_parse::has_raw_hole;
use crate::codebase::postgres::embedded::{CallSqlFragment, CallSqlFragmentAssembly};

/// Whether the joined pieces hold SQL the extractor could not recover: an
/// unrecoverable `append` (an `Opaque` marker) or a raw-text interpolation
/// (`sql_placeholder_N`). Either can add columns, tables, aliases or a predicate
/// on a LATERAL alias (`c IS NOT NULL` needs the whole row), so narrowing stops
/// and each piece is judged alone, as on `main`. A bound value (`$N`) is not
/// raw text. See the rule doc, "Split statements".
pub(super) fn blocks_narrowing(fragments: &[CallSqlFragment]) -> bool {
    fragments
        .iter()
        .any(|f| f.assembly == CallSqlFragmentAssembly::Opaque || has_raw_hole(&f.sql))
}
