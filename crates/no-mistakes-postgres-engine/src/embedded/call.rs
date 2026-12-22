use super::{EmbeddedSqlSourcePosition, SqlByteOrigins};
mod variants;
pub use variants::MAX_FROZEN_OBJECT_SQL_VARIANTS;
pub use variants::{EmbeddedSqlVariant, MAX_EMBEDDED_SQL_VARIANTS};

/// One executor call site and its recovered SQL text. For `Dynamic` calls,
/// `sql_text` keeps identifier placeholders or the prefix before an unresolved fragment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EmbeddedSqlCall {
    /// Concrete alternatives for a recoverable Dynamic call; empty for legacy calls.
    pub variants: Vec<EmbeddedSqlVariant>,
    #[doc(hidden)]
    pub deferred_template: Option<Box<super::walk::Template>>,
    #[doc(hidden)]
    pub identifier_members: Vec<String>,
    #[doc(hidden)]
    pub identifier_failure: Option<String>,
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
    pub execution_range: (u32, u32),
    #[doc(hidden)]
    pub result_type_range: Option<(u32, u32)>,
    #[doc(hidden)]
    pub callback_transport: bool,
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
}

/// One execution of a Rust SQLx query site with its rendered SQL text and the
/// unbounded sources of its generated identifier placeholders. Every execution
/// of a site keeps its own record; read only by the unbounded-identifier rule.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RustSqlExecution {
    pub line: u32,
    #[doc(hidden)]
    pub execution_range: (u32, u32),
    pub callee: String,
    pub sql_text: String,
    #[doc(hidden)]
    pub dynamic: bool,
    pub identifier_origins: Vec<EmbeddedSqlIdentifierOrigin>,
    /// SQL line and column of each generated interpolation marker, before any user-authored
    /// identifier with the same spelling can be confused for it.
    pub recovered_placeholder_positions: Vec<(u32, u32)>,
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
