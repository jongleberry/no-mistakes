use serde::Serialize;
/// Half-open UTF-8 byte offsets into the original module source.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct ModuleSpan {
    pub start: u32,
    pub end: u32,
}
impl From<oxc_span::Span> for ModuleSpan {
    fn from(span: oxc_span::Span) -> Self {
        Self {
            start: span.start,
            end: span.end,
        }
    }
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BindingReference {
    pub span: ModuleSpan,
    pub runtime: bool,
    pub type_only: bool,
    #[serde(skip)]
    pub read: bool,
    /// An erased reference to a value, distinct from a type alias use.
    #[serde(skip)]
    pub type_query: bool,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleBinding {
    pub id: usize,
    pub name: String,
    pub scope_id: usize,
    pub span: ModuleSpan,
    pub imported: bool,
    pub runtime: bool,
    pub type_only: bool,
    pub shadows: Option<usize>,
    pub references: Vec<BindingReference>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleScope {
    pub id: usize,
    pub parent_id: Option<usize>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleImportBinding {
    pub imported: String,
    pub local: String,
    pub kind: String,
    pub type_only: bool,
    pub binding_id: usize,
    pub span: ModuleSpan,
    /// Exact members of a namespace binding, or `None` when any reference
    /// escapes the supported static member syntax.
    #[serde(skip)]
    pub namespace_members: Option<Vec<String>>,
    #[serde(skip)]
    pub namespace_calls: Vec<String>,
    /// Qualified type reads on an ordinary namespace import, separate even for a dual export.
    #[serde(skip)]
    pub namespace_type_members: Vec<String>,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleImport {
    pub specifier: String,
    pub type_only: bool,
    pub span: ModuleSpan,
    pub bindings: Vec<ModuleImportBinding>,
    /// Leading export name of an `import("x").Name` type reference.
    #[serde(skip)]
    pub qualifier: Option<String>,
    /// Export names a bare-looking `typeof import("x")` provably selects. An
    /// empty list is a type assertion that reads no export. `None` is a whole
    /// module type.
    #[serde(skip)]
    pub picked: Option<Vec<String>>,
    /// An `import("x")` type and not an `import` declaration.
    #[serde(skip)]
    pub is_type_reference: bool,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleExport {
    pub specifier: Option<String>,
    pub local: String,
    pub exported: String,
    pub type_only: bool,
    pub span: ModuleSpan,
}
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleLoad {
    pub kind: String,
    pub specifier: String,
    pub span: ModuleSpan,
}
/// `import local = require("specifier")`.
#[derive(Debug, Clone)]
pub struct ImportEquals {
    pub specifier: String,
    pub local: String,
    pub type_only: bool,
}
#[derive(Debug, Clone)]
pub struct RequireBinding {
    pub local: String,
    pub load_start: u32,
    pub scope_id: usize,
    /// A statically named destructured export; `None` means a module value.
    pub imported: Option<String>,
}
#[derive(Debug, Clone, Serialize)]
pub struct ModuleDiagnostic {
    pub kind: String,
    pub message: String,
    pub span: Option<ModuleSpan>,
}
#[derive(Debug, Clone, Default, Serialize)]
pub struct TypeScriptModuleFacts {
    #[serde(rename = "sourceFacts", skip_serializing_if = "Option::is_none")]
    pub source_facts: Option<Box<super::SourceFacts>>,
    #[serde(skip)]
    pub folded_dynamic_imports: Vec<super::static_dynamic::FoldedImport>,
    #[serde(skip)]
    pub receiver_safe_exports: crate::fx::FxHashSet<String>,
    #[serde(skip)]
    pub module_mock_calls: Vec<super::ModuleMockCall>,
    #[serde(skip)]
    pub manual_mocks: Vec<super::ManualMock>,
    #[serde(skip)]
    pub module_mock_actual_spans: Vec<ModuleSpan>,
    /// Potential Node-origin calls, consumed only as unresolved loader findings.
    #[serde(skip)]
    pub node_loader_calls: crate::fx::FxHashMap<u32, Vec<super::node_loaders::NodeLoaderCall>>,
    #[serde(skip)]
    pub require_bindings: Vec<RequireBinding>,
    #[serde(skip)]
    pub mock_import_spans: Vec<ModuleSpan>,
    #[serde(skip)]
    pub spy_members: crate::fx::FxHashMap<usize, Vec<String>>,
    /// Byte ranges of `unsupported` diagnostics that cannot hide an importer
    /// (overloads, ambient declarations, whole-file CommonJS export assignments).
    /// They stay in `diagnostics` so module completeness is unchanged.
    #[serde(skip)]
    pub importer_safe: Vec<(u32, u32)>,
    /// Literal loads through bound and inline `createRequire(import.meta.url)` calls. The
    /// importer rule and `module_reads` use them; public `loads` is unchanged.
    #[serde(skip)]
    pub created_requires: Vec<ModuleLoad>,
    /// Only `module_reads` uses them; their `unsupported` diagnostic is unchanged.
    #[serde(skip)]
    pub import_equals: Vec<ImportEquals>,
    /// Selected properties and receiver calls by literal require offset.
    #[serde(skip)]
    pub require_selectors: crate::fx::FxHashMap<u32, (Vec<String>, Vec<String>)>,
    /// Start offset and message of created-loader uses the importer rule
    /// cannot follow (escaping references, non-literal specifiers).
    #[serde(skip)]
    pub importer_unsafe: Vec<(u32, &'static str)>,
    /// Start offset, selected names, and receiver calls of proven dynamic imports.
    #[serde(skip)]
    pub dynamic_import_selectors: Vec<(u32, Vec<String>, Vec<String>)>,
    /// Start offsets of `import()` and `require()` calls whose module is unused.
    #[serde(skip)]
    pub discarded_loads: crate::fx::FxHashSet<u32>,
    /// Calls naming a mocked module or loading its original inside a mock factory.
    #[serde(skip)]
    pub mocked_loads: crate::fx::FxHashSet<u32>,
    /// Start offsets of `typeof import("x")` types that only type a mocked module.
    #[serde(skip)]
    pub mocked_types: crate::fx::FxHashSet<u32>,
    /// Names an `import()` destructures and never uses, by its start offset.
    #[serde(skip)]
    pub unread_dynamic_names: crate::fx::FxHashMap<u32, Vec<String>>,
    /// Start offsets of `import()` calls whose promise a callback returns to the
    /// function it is passed to: `true` when that function reads only `default`
    /// (React `lazy`, `next/dynamic`), `false` when what it reads is unknown.
    #[serde(skip)]
    pub wrapped_dynamic_imports: crate::fx::FxHashMap<u32, bool>,
    #[serde(skip)]
    pub transparent_receiver_writes: std::sync::Arc<crate::fx::FxHashSet<u32>>,
    #[serde(skip)]
    pub call_arguments:
        Option<std::sync::Arc<crate::fx::FxHashMap<u32, super::arguments::ArgumentValues>>>,
    #[serde(skip)]
    pub path_provenance: Option<std::sync::Arc<super::arguments::PathProvenance>>,
    pub imports: Vec<ModuleImport>,
    /// Qualified inline imports under `typeof` select a value, not an alias.
    #[serde(skip)]
    pub import_type_queries: Vec<u32>,
    pub exports: Vec<ModuleExport>,
    pub bindings: Vec<ModuleBinding>,
    pub scopes: Vec<ModuleScope>,
    pub loads: Vec<ModuleLoad>,
    pub diagnostics: Vec<ModuleDiagnostic>,
}
