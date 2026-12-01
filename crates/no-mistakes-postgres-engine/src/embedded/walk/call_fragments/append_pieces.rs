use super::super::ScopeVisitor;
use super::MAX_PREFIX_BYTES;
use crate::embedded::CallSqlFragment;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;

/// What one `append` contributes to a statement's piece list. Every path that
/// builds fragments from an `append` goes through [`append_pieces`], so an
/// argument that cannot be recovered is never silently dropped.
pub(super) enum AppendPieces {
    Recovered(Vec<CallSqlFragment>),
    /// One `Opaque` marker at the append's position. `blocks_narrowing` reads it.
    Opaque(CallSqlFragment),
}

pub(super) fn append_pieces(
    source: &str,
    site: u32,
    recovered: Vec<CallSqlFragment>,
) -> AppendPieces {
    if recovered.is_empty() {
        let line = byte_offset_to_line(source, site as usize);
        AppendPieces::Opaque(CallSqlFragment::opaque_marker(line, site))
    } else {
        AppendPieces::Recovered(recovered)
    }
}

impl ScopeVisitor<'_> {
    /// The prefix, alternative prefixes and declaration depth an append builds on.
    pub(super) fn builder_context(
        &self,
        key: &(usize, String),
        declared_sql: Option<String>,
    ) -> (Option<String>, Vec<String>, (usize, usize)) {
        self.call_fragment_state.builders.get(key).map_or_else(
            || {
                let sql = declared_sql.filter(|sql| sql.len() <= MAX_PREFIX_BYTES);
                (sql, Vec::new(), (0, 0))
            },
            |trace| {
                let prefixes = trace.alt_prefixes.clone();
                (trace.prefix.clone(), prefixes, trace.decl_depth)
            },
        )
    }
}
