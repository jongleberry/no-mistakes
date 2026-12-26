/// A class declared in a TypeScript namespace body, named by its dotted path
/// from the file's top-level namespace (`Errors.Inner.DeepError`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamespaceMember {
    pub path: String,
    pub id: CallableId,
    /// Reachable from another module: the class and every namespace between it
    /// and the root are `export`ed, and the file exports the root.
    pub exported: bool,
}

/// A top-level (non-ambient) namespace declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamespaceRoot {
    pub name: String,
    /// The names the file exports the namespace as: `export namespace X`, an
    /// `export { X as Y }` clause, or both.
    pub exports: Vec<String>,
    /// A class, function, variable, enum or import shares the name, so a member
    /// access may mean either declaration.
    pub merged: bool,
}

/// A construction written inside a namespace body, so a bare `new Local()` can
/// be resolved against the members of the namespaces around it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamespaceSite {
    pub caller_id: Option<CallableId>,
    pub offset: u32,
    /// Dotted path of the innermost enclosing namespace.
    pub namespace: String,
}

type LoaderForward = (Option<String>, Option<(String, Option<String>)>);

/// A non-literal `require(...)` call whose callee is not a proven non-loader.
/// `shapes`: `(true, s)` exact string, `(false, p)` dynamic string with prefix `p`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicRequireTarget {
    pub offset: u32,
    pub shapes: Vec<(bool, String)>,
}

/// Namespace declarations and the uses of their names in one file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NamespaceFacts {
    /// Exported helper and literal path resolved by a caller-provided loader.
    pub injected_paths: Vec<(String, usize, String)>,
    /// Call offset, parameter position and local name of an imported argument.
    pub imported_arguments: Vec<(u32, usize, String)>,
    /// Effective CommonJS writes in order. A local value masks a previous forward.
    pub forwarded_loaders: Vec<LoaderForward>,
    pub members: Vec<NamespaceMember>,
    pub roots: Vec<NamespaceRoot>,
    /// Every non-ambient namespace path, nested and dotted ones included.
    pub declared: Vec<String>,
    /// Declared namespace/import names read as values other than direct calls,
    /// `new`, `extends`, `instanceof`, or re-exports.
    pub value_uses: Vec<String>,
    /// `(name, byte offset)` for each occurrence in [`Self::value_uses`].
    /// One name may appear more than once. Sorted by name, then offset.
    pub value_use_offsets: Vec<(String, u32)>,
    /// Imports read through one static member, `(local, member)` for
    /// `mod.version`, that are no use of the whole module: only the export the
    /// member names is read.
    pub member_uses: Vec<(String, String)>,
    pub sites: Vec<NamespaceSite>,
    /// `(namespace path, name)` for each value a tracked namespace body
    /// declares: a class, function, enum, namespace, or variable. The name
    /// hides an import of the same name in constructions written in that body.
    /// A namespace declared in several blocks keeps only the exported ones that
    /// all of its blocks share.
    pub locals: Vec<(String, String)>,
    /// Specifiers of `import x = require("...")`, whose module is used whole.
    pub opaque_specifiers: Vec<String>,
    /// `import Local = object.member` as `(local, object, member)`.
    pub import_equals_members: Vec<(String, String, String)>,
    /// `import Local = Other` as `(local, target)`.
    pub import_equals_aliases: Vec<(String, String)>,
    /// `import Local = require("specifier")` as module references for the graph.
    /// `import type` is a type reference.
    pub import_equals: Vec<ExtractedImport>,
    /// `import Local = require("specifier")` as `(local, specifier)`.
    pub import_equals_requires: Vec<(String, String)>,
    /// Local `export` statement `(local, byte offset)`; sourced exports use [`Self::sourced_export_offsets`].
    pub export_name_offsets: Vec<(String, u32)>,
    /// `(specifier, local, exported, byte offset)` of `export { local as exported } from specifier`
    /// and `export * as exported from specifier` (`local` is `*`).
    pub sourced_export_offsets: Vec<(String, String, String, u32)>,
    /// Literal `import()`, `require()`, or type-position `import("...")`
    /// specifiers keyed by the `import` or `require` keyword, with the operation
    /// that loaded the specifier.
    pub literal_import_spans: Vec<(u32, String, ImportKind)>,
    /// Literal patterns and options for direct import.meta.glob calls.
    pub import_meta_globs: Vec<ImportMetaGlob>,
    /// `import.meta.glob` calls recorded as computed loads.
    pub computed_globs: Vec<ComputedGlob>,
    /// Literal module loads through created require bindings, separate from dependency edges.
    #[doc(hidden)]
    pub created_require_specifiers: Vec<String>,
    /// JSON operations retain their base and instance-field marker until indexing.
    #[doc(hidden)]
    pub created_json: Vec<(ExtractedImport, RequireBase, bool)>,
    /// Original spelling by import index, only for JSON loads rebased for resolution.
    #[doc(hidden)]
    pub created_json_sources: Vec<(usize, String)>,
    /// Package imports retain the loader's resolution context for reverse queries.
    #[doc(hidden)]
    pub created_require_redirects: Vec<(String, RequireBase)>,
    /// A created loader reads a computed specifier that could load a module.
    /// Path-only `.resolve()` calls never count as runtime loads.
    pub computed_created_require: bool,
    /// Reverse queries may miss a computed read or lookup, or a relative
    /// JSON target whose loader base could not be resolved.
    pub incomplete_created_require_target: bool,
    /// Literal `require.resolve()` call offsets return paths rather than module values.
    pub literal_require_resolve_offsets: Vec<u32>,
    /// Byte offsets of `require` text that is not a module load: callees proven non-loaders, and JSX text.
    pub non_loader_require_offsets: Vec<u32>,
    /// Byte offsets of `require` callees statically proven to be module loaders (e.g. `module.require`, `createRequire` bindings/properties).
    pub proven_loader_require_offsets: Vec<u32>,
    /// Non-literal `require(...)` calls whose callee is not proven non-loader.
    pub dynamic_require_targets: Vec<DynamicRequireTarget>,
    /// Classes in an ambient declaration or in a module block that is not a
    /// tracked namespace: `declare class`, `declare module`, `declare global`.
    pub unreported_class_ids: Vec<CallableId>,
}

/// Walk state for [`NamespaceFacts`]. The pre-scan fills `facts` before the
/// walk, which adds sites and uses.
#[derive(Default)]
struct NamespaceState {
    facts: NamespaceFacts,
    member_ids: FxHashSet<CallableId>,
    /// Names whose value uses matter: namespace segments, the classes declared
    /// in them, and import locals.
    names: FxHashSet<String>,
    /// Dotted path of every class declared in a tracked namespace, so a bare
    /// reference to one inside its namespace body names it.
    classes: FxHashSet<String>,
    /// Dotted path of each namespace the walk is inside.
    stack: Vec<String>,
    /// Source offsets of identifiers that head a position the graph resolves.
    benign_heads: FxHashSet<u32>,
    /// Declared namespace paths and import names read as a value.
    value_uses: FxHashSet<String>,
    /// Each value-use occurrence, including repeats of one name.
    value_use_offsets: FxHashSet<(String, u32)>,
    /// Imports read through one static member.
    member_uses: FxHashSet<(String, String)>,
    /// Offset of an identifier that is the object of a static member
    /// expression to the member it reads.
    selected: FxHashMap<u32, String>,
    /// The `locals` a body exports, which every block of its namespace shares.
    exported_locals: FxHashSet<(String, String)>,
    /// Paths of namespaces declared without `export` in another namespace's
    /// body: two such blocks of one path are two namespaces.
    private_namespaces: FxHashSet<String>,
    /// Nesting depth of erased type names (`typeof X`, `implements X.I`).
    type_depth: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[doc(hidden)]
pub enum RequireBase {
    Module,
    Literal(String),
    RelativeUrl(String),
    Unknown,
}

fn import_meta_member(expr: &Expression<'_>, property: &str) -> bool {
    matches!(expr.get_inner_expression(), Expression::StaticMemberExpression(member)
        if member.property.name == property
            && matches!(member.object.get_inner_expression(), Expression::ImportMeta(_)))
}

fn module_url(expr: &Expression<'_>) -> bool {
    import_meta_member(expr, "url")
}

fn module_file_reference(expr: &Expression<'_>) -> bool {
    import_meta_member(expr, "url") || import_meta_member(expr, "filename")
}

fn require_base(collector: &ImportCollector, call: &CallExpression<'_>) -> RequireBase {
    let Some(expr) = call.arguments.first().and_then(Argument::as_expression) else {
        return RequireBase::Unknown;
    };
    if module_file_reference(expr)
        || matches!(expr.get_inner_expression(), Expression::Identifier(id)
            if id.name == "__filename" && collector.callee_binding_scope("__filename").is_none())
    {
        return RequireBase::Module;
    }
    if let Expression::NewExpression(new) = expr.get_inner_expression() {
        if matches!(new.callee.get_inner_expression(), Expression::Identifier(id) if id.name == "URL")
            && collector.callee_binding_scope("URL").is_none()
            && new.arguments.get(1).and_then(Argument::as_expression).is_some_and(module_url)
        {
            return new.arguments.first()
                .and_then(Argument::as_expression)
                .and_then(static_import_specifier)
                .map_or(RequireBase::Unknown, RequireBase::RelativeUrl);
        }
    }
    static_import_specifier(expr).map_or(RequireBase::Unknown, RequireBase::Literal)
}
