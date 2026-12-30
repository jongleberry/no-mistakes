use crate::extract::{
    CallableId, ExportedBinding, TextOrigin, ValueBinding, ValueExpression, ValueType,
};
use crate::fx::{FxHashMap, FxHashSet};

/// Facts only the identifier rule reads.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IdentifierRuleFacts {
    pub template_returns: FxHashMap<usize, Vec<String>>,
    pub helper_arguments: Option<std::sync::Arc<crate::extract::TextOrigins>>,
    pub template_origins: FxHashMap<usize, TextOrigin>,
    pub ambient_process_scopes: FxHashSet<usize>,
    /// Parameter index per dependent return hole, or None for a transformation.
    pub parameter_holes: FxHashMap<(usize, usize), Option<usize>>,
    /// Computed return index to the lexical record read by that return.
    pub record_returns: FxHashMap<usize, (usize, String)>,
    pub opaque_identifier_returns: FxHashSet<CallableId>,
    /// Unchanged scalar parameters supplied by literal Vitest tables.
    pub each_parameters: FxHashMap<usize, FxHashSet<String>>,
    /// Fields another callback may have overwritten on the same object row.
    pub mutated_each_parameters: FxHashMap<usize, FxHashSet<String>>,
    /// Locals as an identifier source reads them.
    pub locals: Vec<ValueBinding>,
    /// What a `let` that statements write again started with. It is a source of
    /// the local, never a proof of what it holds.
    pub overwritten: Vec<ValueBinding>,
    /// Shapes of the module's interfaces and string enums, apart from
    /// `type_shapes`, which the dependency graph also reads.
    pub interfaces: FxHashMap<String, ValueType>,
    /// Base interface names referenced by each unparameterized `extends` clause.
    pub interface_extends: FxHashMap<String, Vec<String>>,
    /// Module-level `const` plain objects whose keys are statically known.
    pub static_key_objects: FxHashSet<String>,
    /// Interfaces and enums exported where declared, and names exported by
    /// `export default Name`, apart from `type_exports`, which other rules also
    /// read.
    pub interface_exports: Vec<ExportedBinding>,
    /// The annotation of a destructured object parameter, by the scope and name
    /// of each binding it declares.
    pub pattern_types: FxHashMap<usize, FxHashMap<String, ValueType>>,
    /// Spans of loop statements.
    pub loops: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClosedStringRegistry {
    pub name: String,
    pub scope: usize,
    pub declared_at: u32,
    pub keys: Vec<String>,
    pub kind: RegistryKind,
    pub const_tuple: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryKind {
    Object,
    Array,
    Map,
    Set,
    MetadataArray,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundedBinding {
    pub name: String,
    pub scope: usize,
    pub declared_at: u32,
    pub source: Option<(String, usize)>,
    pub members: Vec<String>,
    pub requires_guard: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowHelper {
    pub owner: CallableId,
    pub source: (String, usize),
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiniteIdentifierGuard {
    pub context: Option<CallableId>,
    pub name: String,
    pub members: Vec<String>,
    pub from: u32,
    pub until: u32,
    pub kind: GuardKind,
    pub subject: Option<GuardSubject>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardKind {
    ClosedSet {
        collection: String,
        method: SetMethod,
        scope: Option<usize>,
    },
    Assertion {
        callee: String,
        argument: usize,
        call: u32,
    },
    Lookup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetMethod {
    Has,
    Includes,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryMutation {
    pub export_only: bool,
    pub name: String,
    pub scope: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifierWrite {
    pub context: Option<CallableId>,
    pub scope: usize,
    pub name: String,
    pub members: Vec<Option<String>>,
    pub at: u32,
    pub assigned: Option<Box<IdentifierAssignment>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifierAssignment {
    pub completed_at: u32,
    pub owner: Option<CallableId>,
    pub unconditional: bool,
    pub value: ValueExpression,
    /// Which parts of `value` are written as literals.
    pub origin: Option<TextOrigin>,
    pub initial: Option<Box<IdentifierInitializer>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifierInitializer {
    pub declared_at: u32,
    pub owner: Option<CallableId>,
    pub value: ValueExpression,
    pub origin: Option<TextOrigin>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuardSubject {
    Binding {
        scope: usize,
        declared_at: u32,
    },
    Parameter {
        scope: usize,
        owner: CallableId,
        index: usize,
    },
}

#[derive(Debug)]
pub struct GuardCall {
    pub index: usize,
    pub subject: Option<ValueExpression>,
    pub collection_scope: Option<usize>,
}

/// Membership tests, noted until the program is visited, and the points where
/// a function other than the running one can run.
#[derive(Debug, Default)]
pub struct BranchGuards {
    pub tests: Vec<BranchGuard>,
    /// (function, end) of every call, `new`, `await` and `yield` in it, and
    /// (function, start) of every `for await`.
    pub interruptions: Vec<(Option<CallableId>, u32)>,
    /// The end of each membership call. `has` and `includes` write nothing.
    pub checks: crate::fx::FxHashSet<u32>,
}

/// A membership test that holds in one branch.
#[derive(Debug)]
pub struct BranchGuard {
    pub call: u32,
    pub collection: String,
    pub method: SetMethod,
    pub place: GuardPlace,
}

/// Where a check stands, and the range it proves its subject for.
#[derive(Debug, Clone, Copy)]
pub struct GuardPlace {
    pub context: Option<CallableId>,
    /// The end of the checking call.
    pub checked: u32,
    /// The arm between `checked` and `from` that never reaches `from`.
    pub skipped: (u32, u32),
    pub from: u32,
    pub until: u32,
}
