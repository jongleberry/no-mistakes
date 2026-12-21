use crate::codebase::lang_frontends::native_syntax_gaps::NativeSyntaxGap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustCallableDecl {
    pub mod_path: Vec<String>,
    pub owner_type: Option<String>,
    pub name: String,
    pub canonical_scope: String,
    pub block_id: usize,
    pub start_byte: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustUseBinding {
    pub mod_path: Vec<String>,
    pub block_id: usize,
    pub alias: String,
    pub segments: Vec<String>,
    pub absolute: bool,
    pub is_glob: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RustLocalKind {
    /// Local value binding (variable, parameter, closure parameter) with optional
    /// proven receiver type path (e.g. `["SafeClient"]` or `["api", "Client"]`).
    Value { type_path: Option<Vec<String>> },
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
        receiver_type_path: Option<Vec<String>>,
        is_self: bool,
        method: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RustInvocation {
    pub start_byte: usize,
    pub end_byte: usize,
    pub line: u32,
    pub mod_path: Vec<String>,
    pub impl_type: Option<String>,
    pub caller_scope: Option<String>,
    pub block_id: usize,
    pub source_callee: String,
    pub kind: RustCallKind,
    pub in_error_node: bool,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct RustFileInvocations {
    pub decls: Vec<RustCallableDecl>,
    pub types: Vec<(Vec<String>, String)>,
    pub external_mods: Vec<(Vec<String>, String)>,
    pub inline_mods: Vec<(Vec<String>, String)>,
    pub uses: Vec<RustUseBinding>,
    pub block_parents: Vec<Option<usize>>,
    pub locals: Vec<RustLocalBinding>,
    pub invocations: Vec<RustInvocation>,
    pub syntax_gaps: Vec<NativeSyntaxGap>,
}
