use super::super::{ParamAppendOwner, SqlByteOrigins};
use super::CallSqlPrefixEnd;

/// Fragment contributing to an unanalyzable executor call or builder parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSqlFragment {
    pub sql: String,
    pub line: u32,
    pub span: (u32, u32),
    pub context_sql: Option<String>,
    pub append_site: Option<u32>,
    /// A nested function appends to a builder owned by an outer scope.
    pub deferred_append: bool,
    pub assembly: CallSqlFragmentAssembly,
    pub source_origins: SqlByteOrigins,
    pub preceding_tokens: Option<CallSqlPrefixEnd>,
    pub append_owner: Option<ParamAppendOwner>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CallSqlFragmentAssembly {
    #[default]
    Whole,
    OpaqueConcatenation(Option<Box<CallSqlFragment>>),
    TrailingPiece,
    /// Marks an `append` whose argument cannot be recovered. It carries no
    /// SQL (`sql` is empty) and sits at the append's position in the list.
    Opaque,
}

impl CallSqlFragment {
    pub fn opaque_marker(line: u32, site: u32) -> Self {
        Self {
            sql: String::new(),
            line,
            span: (site, site),
            context_sql: None,
            append_site: Some(site),
            deferred_append: false,
            assembly: CallSqlFragmentAssembly::Opaque,
            source_origins: Default::default(),
            preceding_tokens: None,
            append_owner: None,
        }
    }
}
