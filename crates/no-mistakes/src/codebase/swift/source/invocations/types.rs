use crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftCallableDecl {
    pub owner_type: Option<String>,
    pub name: String,
    pub canonical_scope: String,
    pub is_init: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftScopedImport {
    pub module: String,
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftTypeAlias {
    pub block_id: usize,
    pub alias: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SwiftLocalKind {
    Value { type_name: Option<String> },
    LocalFn { canonical_scope: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftLocalBinding {
    pub block_id: usize,
    pub name: String,
    pub kind: SwiftLocalKind,
    pub declared_at: usize,
    pub is_member: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SwiftCallKind {
    Bare {
        name: String,
    },
    Member {
        receiver_chain: Vec<String>,
        receiver_constructed_type: Option<String>,
        is_self: bool,
        member: String,
    },
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftInvocation {
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: u32,
    pub owner_type: Option<String>,
    pub caller_scope: Option<String>,
    pub block_id: usize,
    pub source_callee: String,
    pub kind: SwiftCallKind,
    pub in_error_node: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SwiftFileInvocations {
    pub decls: Vec<SwiftCallableDecl>,
    pub type_decls: Vec<String>,
    pub scoped_imports: Vec<SwiftScopedImport>,
    pub typealiases: Vec<SwiftTypeAlias>,
    pub block_parents: Vec<Option<usize>>,
    pub locals: Vec<SwiftLocalBinding>,
    pub invocations: Vec<SwiftInvocation>,
    pub syntax_gaps: Vec<NativeSyntaxGap>,
}
