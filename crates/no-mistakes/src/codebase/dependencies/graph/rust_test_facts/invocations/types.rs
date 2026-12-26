use crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RustVisibility {
    /// `pub` without a restriction.
    Public,
    /// `pub(crate)`.
    Crate,
    /// `pub(super)`.
    Super,
    /// `pub(in path)`, with the segments of the path.
    In(Vec<String>),
    /// A restricted form the parser cannot read.
    Unreadable,
    /// No modifier or `pub(self)`.
    Private,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustCallableDecl {
    pub mod_path: Vec<String>,
    pub owner_type: Option<String>,
    pub name: String,
    pub canonical_scope: String,
    pub return_type: Option<RustTypePath>,
    pub block_id: usize,
    pub start_byte: usize,
    pub is_local_fn: bool,
    pub visibility: RustVisibility,
    /// Declared in a trait body or a trait impl: the function carries no
    /// visibility of its own, so the type or trait visibility decides.
    pub trait_member: bool,
    pub implemented_trait: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustUseBinding {
    pub mod_path: Vec<String>,
    pub block_id: usize,
    pub alias: String,
    pub segments: Vec<String>,
    pub absolute: bool,
    pub is_glob: bool,
    pub visibility: RustVisibility,
}

#[derive(Clone, Copy)]
pub(crate) struct ResolveScope<'a> {
    pub file: &'a std::path::Path,
    pub mod_path: &'a [String],
    pub block_id: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustTypePath {
    pub segments: Vec<String>,
    pub absolute: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RustTypeRef {
    /// Directly proven type path (type annotation, parameter type, or struct literal).
    Path(RustTypePath),
    /// Return type of a path call expression, resolved via the callee's declared return type.
    CallReturn {
        segments: Vec<String>,
        absolute: bool,
        call_offset: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RustLocalKind {
    /// Local value binding (variable, parameter, closure parameter) with optional
    /// proven receiver type provenance.
    Value { type_ref: Option<RustTypeRef> },
    /// Nested local function declaration with canonical scope in this file.
    LocalFn { canonical_scope: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustLocalBinding {
    pub block_id: usize,
    pub name: String,
    pub kind: RustLocalKind,
    pub declared_at: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RustCallKind {
    Path {
        segments: Vec<String>,
        absolute: bool,
    },
    Method {
        receiver_ident: Option<String>,
        receiver_type: Option<RustTypeRef>,
        is_self: bool,
        method: String,
    },
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustInvocation {
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: u32,
    pub mod_path: Vec<String>,
    pub impl_type: Option<String>,
    /// Resolve synthesized Self paths where the impl names its type.
    pub impl_block: usize,
    pub impl_type_is_concrete: bool,
    pub caller_scope: Option<String>,
    pub block_id: usize,
    pub source_callee: String,
    pub kind: RustCallKind,
    pub in_error_node: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustExternalMod {
    pub mod_path: Vec<String>,
    pub name: String,
    pub explicit_path: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RustFileInvocations {
    pub decls: Vec<RustCallableDecl>,
    pub types: Vec<(Vec<String>, String, RustVisibility)>,
    pub type_aliases: Vec<(String, String)>,
    /// `(mod_path, enum name, variant names)` — enum variants are what
    /// `use Enum::*` brings into scope.
    pub enums: Vec<(Vec<String>, String, Vec<String>)>,
    pub external_mods: Vec<RustExternalMod>,
    /// `(mod_path, name, block)`: the block holds the module's own `use` items.
    pub inline_mods: Vec<(Vec<String>, String, usize)>,
    pub uses: Vec<RustUseBinding>,
    pub block_parents: Vec<Option<usize>>,
    pub type_parameters: crate::fx::FxHashMap<usize, GenericScope>,
    pub locals: Vec<RustLocalBinding>,
    pub invocations: Vec<RustInvocation>,
    pub syntax_gaps: Vec<NativeSyntaxGap>,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericScope {
    pub module: Vec<String>,
    pub names: Vec<String>,
}
