use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap;
pub(crate) use crate::codebase::lang_frontends::scoped_binding_index::{
    NativeLocalBinding as SwiftLocalBinding, NativeLocalKind as SwiftLocalKind,
};
use std::path::PathBuf;

pub(super) type TargetPair = (
    ResolvedCallTarget,
    Option<(PathBuf, String)>,
    InvocationKind,
);

pub(super) enum SwiftLookup {
    Found(TargetPair),
    Ambiguous,
    NotFound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftCallableDecl {
    pub owner_type: Option<String>,
    pub block_id: usize,
    pub base: String,
    pub(super) params: Vec<super::signature::Parameter>,
    pub fixed: bool,
    pub private: bool,
    pub dynamic: bool,
    pub extension_member: bool,
    pub canonical_scope: String,
    pub is_static: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftScopedImport {
    pub module: String,
    pub symbol: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SwiftTypeAlias {
    pub(super) file_only: bool,
    pub(super) exported: bool,
    pub block_id: usize,
    pub closure: bool,
    pub alias: String,
    pub target: String,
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
    pub(super) static_context: Option<bool>,
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: u32,
    pub owner_type: Option<String>,
    pub caller_scope: Option<String>,
    pub block_id: usize,
    pub source_callee: String,
    pub kind: SwiftCallKind,
    pub(super) args: Vec<super::signature::Argument>,
    pub in_error_node: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct SwiftFileInvocations {
    pub decls: Vec<SwiftCallableDecl>,
    pub(super) type_decls: Vec<(String, Dispatch)>,
    pub type_blocks: crate::fx::FxHashMap<usize, String>,
    pub whole_module_imports: Vec<String>,
    pub exported_imports: Vec<String>,
    pub scoped_imports: Vec<SwiftScopedImport>,
    pub typealiases: Vec<SwiftTypeAlias>,
    pub block_parents: Vec<Option<usize>>,
    pub locals: Vec<SwiftLocalBinding>,
    pub invocations: Vec<SwiftInvocation>,
    pub syntax_gaps: Vec<NativeSyntaxGap>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Dispatch {
    Fixed,
    Class,
    Dynamic,
    Protocol(crate::fx::FxHashSet<String>),
}

impl Dispatch {
    pub fn proven(&self, decl: &SwiftCallableDecl) -> bool {
        if decl.dynamic {
            return false;
        }
        match self {
            Self::Protocol(requirements) => {
                decl.extension_member
                    && !requirements
                        .contains(&super::signature::signature(&decl.base, &decl.params))
            }
            Self::Fixed => true,
            Self::Class => decl.fixed || decl.extension_member,
            Self::Dynamic => decl.fixed,
        }
    }
}
