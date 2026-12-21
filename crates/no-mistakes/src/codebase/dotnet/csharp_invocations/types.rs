use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpCallableDecl {
    pub namespace: Option<String>,
    pub owner_type: Option<String>,
    pub name: String,
    pub base_scope: String,
    pub canonical_scope: String,
    pub type_arity: usize,
    pub param_sig: String,
    pub is_ctor: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpUsingAlias {
    pub alias: String,
    pub target: String,
    pub enclosing_namespace: Option<String>,
    pub is_global: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpStaticUsing {
    pub target: String,
    pub enclosing_namespace: Option<String>,
    pub is_global: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpNamespaceUsing {
    pub namespace: String,
    pub enclosing_namespace: Option<String>,
    pub is_global: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CSharpLocalKind {
    Value { type_name: Option<String> },
    LocalFn { canonical_scope: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpLocalBinding {
    pub block_id: usize,
    pub name: String,
    pub kind: CSharpLocalKind,
    pub declared_at: usize,
    pub is_member: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CSharpCallKind {
    Bare {
        name: String,
    },
    Member {
        receiver_chain: Vec<String>,
        receiver_created_type: Option<String>,
        is_this: bool,
        member: String,
    },
    Construct {
        type_name: String,
    },
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpInvocation {
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: u32,
    pub namespace: Option<String>,
    pub owner_type: Option<String>,
    pub caller_scope: Option<String>,
    pub caller_decl_idx: Option<usize>,
    pub block_id: usize,
    pub source_callee: String,
    pub invocation_kind: InvocationKind,
    pub type_arity: usize,
    pub kind: CSharpCallKind,
    pub in_error_node: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CSharpFileInvocations {
    pub decls: Vec<CSharpCallableDecl>,
    pub type_decls: Vec<(Option<String>, String)>,
    pub using_aliases: Vec<CSharpUsingAlias>,
    pub static_usings: Vec<CSharpStaticUsing>,
    pub namespace_usings: Vec<CSharpNamespaceUsing>,
    pub block_parents: Vec<Option<usize>>,
    pub locals: Vec<CSharpLocalBinding>,
    pub invocations: Vec<CSharpInvocation>,
    pub syntax_gaps: Vec<NativeSyntaxGap>,
}
