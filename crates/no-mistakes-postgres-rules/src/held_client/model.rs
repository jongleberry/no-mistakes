use rustc_hash::{FxHashMap, FxHashSet};

#[path = "model_types.rs"]
mod model_types;
pub use model_types::{ClassField, FieldWrite, LocalAlias, TypedParameter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FileId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CallableKey {
    pub file: FileId,
    pub callable_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PoolId {
    pub file: FileId,
    pub construct_offset: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgExpr {
    Undefined,
    Array,
    Object(FxHashMap<String, ArgExpr>),
    Local {
        scope: usize,
        name: String,
    },
    Callable(u32),
    Call(u32),
    Member(Box<ArgExpr>, String),
    /// `this.name` or `this.#name`, read at `at` in an instance of the class at `class`.
    Field {
        class: u32,
        name: String,
        at: u32,
    },
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportKind {
    Named,
    Default,
    Namespace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportBinding {
    pub target_file: Option<FileId>,
    pub specifier: String,
    pub imported: String,
    pub kind: ImportKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportBinding {
    pub exported: String,
    pub local: String,
    pub reexport_file: Option<FileId>,
    pub reexport_specifier: Option<String>,
    pub is_type_only: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConstructSite {
    pub offset: u32,
    pub specifier: String,
    pub export_path: String,
    pub target_file: Option<FileId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BindingConstruct {
    pub scope: usize,
    pub name: String,
    pub construct: ConstructSite,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReturnExpr {
    Expr(ArgExpr),
    Construct(ConstructSite),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldCheckout {
    pub owner: Option<u32>,
    pub client_names: Vec<String>,
    /// Declaring lexical scope of each entry in `client_names`, in the same order.
    pub client_scopes: Vec<Option<usize>>,
    /// Aliases hidden by a nested redeclaration; only closed-over helpers release them.
    pub hidden_names: Vec<String>,
    pub hidden_scopes: Vec<Option<usize>>,
    pub connect_offset: u32,
    pub hold_start: u32,
    pub hold_end: u32,
    pub factory_end_methods: Option<Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosureGuard {
    pub parameter: Option<usize>,
    pub properties: Vec<String>,
    pub owner: u32,
    pub name: String,
    /// Declaring lexical scope of the released binding, resolved from the helper.
    pub name_scope: Option<usize>,
    pub immediate_call: Option<u32>,
    pub requires_checkout: Option<(u32, u32)>,
    pub after_release: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDecl {
    pub owner: u32,
    pub index: usize,
    pub scope: usize,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallTarget {
    RepoCallable {
        callee: CallableKey,
        specifier: Option<String>,
        export_path: Option<String>,
        target_export: Option<String>,
    },
    PackageExport {
        specifier: String,
        export_path: String,
    },
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallSite {
    pub caller_id: Option<u32>,
    pub line: u32,
    pub offset: u32,
    /// End of the call expression, which tells it from a call chained on it.
    pub end: u32,
    pub awaited: bool,
    pub callback_join: bool,
    pub source_callee: String,
    pub callee_expr: ArgExpr,
    pub arguments: Vec<ArgExpr>,
    pub bound_count: usize,
    pub spread_at: Option<usize>,
    pub target: CallTarget,
}

#[derive(Debug, Default, Clone)]
pub struct FileProjection {
    pub path: String,
    pub imports: FxHashMap<String, ImportBinding>,
    pub exports: Vec<ExportBinding>,
    pub star_reexports: Vec<FileId>,
    /// `export * from` specifiers that lead to no checked file, such as `"pg"`.
    pub star_packages: Vec<String>,
    pub scoped_callables: FxHashMap<usize, FxHashMap<String, u32>>,
    pub module_callables: FxHashMap<String, u32>,
    pub binding_constructs: Vec<BindingConstruct>,
    pub callable_returns: FxHashMap<u32, Vec<ReturnExpr>>,
    pub held_checkouts: Vec<HeldCheckout>,
    pub closure_guards: Vec<ClosureGuard>,
    pub parameters: Vec<ParamDecl>,
    pub parameter_defaults: FxHashMap<(u32, usize), ArgExpr>,
    pub local_aliases: Vec<LocalAlias>,
    /// Aliases of a value that got a property write, as in `same.options.max = 1`. The
    /// name keeps its pool, but its methods may be replaced.
    pub written_aliases: Vec<LocalAlias>,
    pub typed_parameters: Vec<TypedParameter>,
    pub class_fields: Vec<ClassField>,
    pub field_writes: Vec<FieldWrite>,
    /// `import type` bindings. They have no value, so `imports` does not hold them.
    pub type_imports: FxHashMap<String, ImportBinding>,
    pub reassigned: FxHashSet<u32>,
    pub generator_callables: FxHashSet<u32>,
    pub detached_results: FxHashSet<(u32, u32)>,
    pub call_sites: Vec<CallSite>,
    /// (direct await, earliest guaranteed await including branching operands).
    pub first_suspension: FxHashMap<u32, (u32, u32)>,
}

#[derive(Debug, Default, Clone)]
pub struct ProjectProjection {
    pub files: Vec<FileProjection>,
}

impl ProjectProjection {
    pub fn file(&self, id: FileId) -> &FileProjection {
        &self.files[id.0 as usize]
    }
}
