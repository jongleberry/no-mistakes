use super::{EmbeddedSqlSourcePosition, SqlByteOrigins};
pub mod forms_limit;
mod receiver_evidence;
mod rust_sql;
mod unresolved;
mod variants;
pub use receiver_evidence::EmbeddedSqlReceiverEvidence;
pub use rust_sql::RustSqlExecution;
pub use variants::MAX_FROZEN_OBJECT_SQL_VARIANTS;
pub use variants::{EmbeddedSqlVariant, MAX_EMBEDDED_SQL_VARIANTS};

/// One executor call site and its recovered SQL text. For `Dynamic` calls,
/// `sql_text` keeps identifier placeholders or the prefix before an unresolved fragment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EmbeddedSqlCall {
    /// Concrete alternatives for a recoverable Dynamic call; empty for legacy calls.
    pub variants: Vec<EmbeddedSqlVariant>,
    /// An interpolation read a member of a local const object that is mutated elsewhere.
    #[doc(hidden)]
    pub poisoned_member: bool,
    #[doc(hidden)]
    pub poisoned_member_position: Option<(u32, u32)>,
    #[doc(hidden)]
    pub deferred_template: Option<Box<super::walk::Template>>,
    #[doc(hidden)]
    pub identifier_members: Vec<String>,
    #[doc(hidden)]
    pub identifier_failure: Option<String>,
    #[doc(hidden)]
    pub unresolved_input: Option<Box<str>>,
    #[doc(hidden)]
    pub unproven_receiver_evidence: Option<EmbeddedSqlReceiverEvidence>,
    pub lock_scope_analysis: bool,
    #[doc(hidden)]
    pub track_share_lock_writes: bool,
    #[doc(hidden)]
    pub track_redundant_prelocks: bool,
    #[doc(hidden)]
    pub next_discarded_query: Option<u32>,
    #[doc(hidden)]
    pub stable_prelock_parameters: Vec<bool>,
    pub helper_definition: bool,
    pub lock_helper: Option<Box<(String, u32)>>,
    #[doc(hidden)]
    pub local_lock_helper_offset: Option<u32>,
    #[doc(hidden)]
    pub candidate_transactions: Vec<u32>,
    pub transaction_id: Option<u32>,
    #[doc(hidden)]
    pub caller_transaction_id: Option<u32>,
    pub transaction_line: Option<u32>,
    #[doc(hidden)]
    pub transaction_isolation: no_mistakes_postgres_sql::statement_facts::SqlIsolation,
    pub executor_transaction_known: bool,
    pub execution_unconditional: bool,
    #[doc(hidden)]
    pub execution_awaited: bool,
    #[doc(hidden)]
    pub execution_loop: Option<u32>,
    #[doc(hidden)]
    pub execution_scope: u32,
    #[doc(hidden)]
    pub origin_range: (u32, u32),
    #[doc(hidden)]
    pub execution_range: (u32, u32),
    #[doc(hidden)]
    pub await_ranges: Vec<(u32, u32)>,
    #[doc(hidden)]
    pub execution_escaped: bool,
    #[doc(hidden)]
    pub result_type_range: Option<(u32, u32)>,
    #[doc(hidden)]
    pub callback_transport: bool,
    #[doc(hidden)]
    pub lock_helper_origin: bool,
    /// Caught try-block offset and whether the call runs on its straight-line path.
    #[doc(hidden)]
    pub execution_try: Option<(u32, bool)>,
    #[doc(hidden)]
    pub bound_value_origins: Vec<(u32, u32, u32)>,
    #[doc(hidden)]
    pub bound_value_sql: Option<String>,
    pub bound_parameters: Vec<Option<String>>,
    pub line: u32,
    pub callee: String,
    pub sql_text: Option<String>,
    pub kind: EmbeddedSqlKind,
    pub declaration_line: Option<u32>,
    /// Compact physical-line mapping for literal and template recovery.
    pub sql_source_positions: Vec<EmbeddedSqlSourcePosition>,
    #[doc(hidden)]
    pub sql_source_offsets: SqlByteOrigins,
    /// SQL line and column of each generated interpolation marker, before any user-authored
    /// identifier with the same spelling can be confused for it.
    pub recovered_placeholder_positions: Vec<(u32, u32)>,
    /// The composition of this call's forms hit the alternative limit, so the
    /// call is unresolved because there are too many forms, not because the
    /// SQL is necessarily dynamic.
    pub forms_limit_exceeded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmbeddedSqlIdentifierOrigin {
    pub placeholder: u32,
    pub target: String,
    pub kind: EmbeddedSqlIdentifierOriginKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddedSqlIdentifierOriginKind {
    Parameter,
    Environment,
}

impl EmbeddedSqlCall {
    #[doc(hidden)]
    pub fn source_offset_at_sql_offset(&self, offset: usize) -> Option<usize> {
        self.variants
            .first()
            .map_or_else(
                || {
                    self.sql_source_offsets
                        .get(offset)
                        .filter(|offset| *offset != 0)
                },
                |variant| variant.sql_source_offsets.get(offset),
            )
            .map(|offset| offset as usize)
    }

    #[doc(hidden)]
    pub fn source_offset_at_sql_position(
        &self,
        sql: &str,
        line: usize,
        column: usize,
    ) -> Option<usize> {
        let mut current = (1, 1);
        for (offset, character) in sql.char_indices() {
            if current == (line, column) {
                return self.source_offset_at_sql_offset(offset);
            }
            if character == '\n' {
                current = (current.0 + 1, 1);
            } else {
                current.1 += 1;
            }
        }
        None
    }

    #[doc(hidden)]
    pub fn forget_transaction(&mut self) {
        self.transaction_id = None;
        self.transaction_line = None;
        self.transaction_isolation = Default::default();
        self.executor_transaction_known = false;
    }
}

/// How executed SQL was recovered from TypeScript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum EmbeddedSqlKind {
    #[default]
    Inline,
    ImmutableLocal,
    Composed,
    Dynamic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamAppendOwner {
    /// Identity of the helper and builder parameter this append extends.
    pub id: u32,
    /// Explicit `if`/`else` arms enclosing the append, outermost first.
    pub branches: Vec<(u32, bool)>,
}
