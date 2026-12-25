use super::EmbeddedSqlIdentifierOrigin;

/// One execution of a Rust SQLx query site with its rendered SQL text and the
/// unbounded sources of its generated identifier placeholders. Every execution
/// of a site keeps its own record; read only by the unbounded-identifier rule.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RustSqlExecution {
    pub line: u32,
    #[doc(hidden)]
    pub execution_range: (u32, u32),
    /// The resolved SQLx function behind this execution. `None` is a QueryBuilder
    /// execution: it has no SQLx function name, so `executorNames` cannot select
    /// or exclude it and it stays selected for every profile.
    pub callee: Option<String>,
    pub sql_text: String,
    #[doc(hidden)]
    pub dynamic: bool,
    pub identifier_origins: Vec<EmbeddedSqlIdentifierOrigin>,
    /// SQL line and column of each generated interpolation marker, before any user-authored
    /// identifier with the same spelling can be confused for it.
    pub recovered_placeholder_positions: Vec<(u32, u32)>,
    /// Why checking this execution is incomplete, when it is: the composition
    /// overflowed the alternative limit, or the rendered text does not parse
    /// although an unbounded identifier origin is present. A proven unbounded
    /// origin ends as a finding or as this entry, never as silence.
    pub incomplete: Option<String>,
}
