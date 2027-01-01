use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap;
pub(crate) use crate::codebase::lang_frontends::scoped_binding_index::{
    NativeLocalBinding as CSharpLocalBinding, NativeLocalKind as CSharpLocalKind,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpCallableDecl {
    pub namespace: Option<String>,
    pub owner_type: Option<String>,
    pub name: String,
    pub base_scope: String,
    pub canonical_scope: String,
    pub type_arity: usize,
    pub parameters: Vec<Parameter>,
    pub shape: super::extensions::MethodShape,
    pub is_ctor: bool,
    pub conditional: bool,
    pub access: super::access::Access,
    pub constrained: bool,
    pub in_interface: bool,
    pub runtime_dispatch: bool,
    pub parent_decl_idx: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpUsingAlias {
    pub alias: String,
    pub target: String,
    pub enclosing_namespace: Option<String>,
    pub is_global: bool,
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpStaticUsing {
    pub target: String,
    pub enclosing_namespace: Option<String>,
    pub is_global: bool,
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CSharpNamespaceUsing {
    pub namespace: String,
    pub enclosing_namespace: Option<String>,
    pub is_global: bool,
    pub conditional: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Parameter {
    pub name: String,
    pub ty: String,
    pub mode: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Argument {
    pub mode: Option<&'static str>,
    pub name: Option<String>,
    pub value: ArgumentValue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ArgumentValue {
    Exact(&'static str),
    Binding(String),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum CSharpCallKind {
    Base {
        owner: String,
        member: String,
    },
    Bare {
        name: String,
    },
    Member {
        receiver_chain: Vec<String>,
        receiver_created_type: Option<String>,
        literal_type: Option<&'static str>,
        is_this: bool,
        member: String,
    },
    Assign {
        name: String,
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
    pub conditional: bool,
    pub kind: CSharpCallKind,
    pub arguments: Vec<Argument>,
    pub in_error_node: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CSharpFileInvocations {
    pub decls: Vec<CSharpCallableDecl>,
    pub type_decls: Vec<String>,
    pub file_local_types: Vec<String>,
    pub using_aliases: Vec<CSharpUsingAlias>,
    pub static_usings: Vec<CSharpStaticUsing>,
    pub namespace_usings: Vec<CSharpNamespaceUsing>,
    pub block_parents: Vec<Option<usize>>,
    pub locals: Vec<CSharpLocalBinding>,
    pub local_fn_bindings: Vec<(usize, usize)>,
    pub invocations: Vec<CSharpInvocation>,
    pub syntax_gaps: Vec<NativeSyntaxGap>,
}
