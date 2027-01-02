use crate::schema::ImportRef;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::sync::Arc;
mod classes;
mod containers;
pub mod evaluate;
mod extract;
mod functions;
mod syntax;
mod tags;
mod vocab;
pub use containers::{ContainerFacts, ContainerReferences, Trial};
pub use extract::collect;
pub use vocab::{ACTIONS, LOCATORS, MATCHERS};

pub(crate) fn page_parameter(params: &oxc_ast::ast::FormalParameters<'_>) -> Option<SymbolId> {
    syntax::fixture(params.items.first().map(|param| &param.pattern), "page")
}

#[derive(Clone, Debug)]
pub struct LowerError {
    pub line: u32,
    pub reason: &'static str,
}

pub enum TestBody {
    Statements(Vec<Statement>),
    Unsupported(LowerError),
    Opaque,
}

#[derive(Default)]
pub struct FileFacts {
    pub tests: Vec<Test>,
    pub classes: FxHashMap<String, Class>,
    pub const_strings: FxHashMap<SymbolId, Arc<str>>,
    /// Top-level functions by local name, or `default` for an anonymous export.
    pub functions: FxHashMap<Arc<str>, Result<Function, &'static str>>,
    pub nested: FxHashMap<SymbolId, Result<Function, &'static str>>,
    /// Binding names, and whether the binding is top-level.
    pub names: FxHashMap<SymbolId, (Arc<str>, bool)>,
}

pub struct Function {
    pub params: Vec<Param>,
    pub rest: Option<SymbolId>,
    pub body: Vec<Statement>,
}

pub enum Param {
    Name(SymbolId, Option<Value>),
    Object(Vec<(Arc<str>, SymbolId, Option<Value>)>),
}

pub enum BindingTarget {
    Name(SymbolId),
    Array(Vec<Option<SymbolId>>),
    Object(Vec<(Arc<str>, SymbolId)>),
}

pub struct Test {
    pub registrar: ImportRef,
    pub registrar_factory: bool,
    pub registrar_binding: Option<SymbolId>,
    pub page: Option<SymbolId>,
    pub context: Option<SymbolId>,
    pub custom_fixtures: Vec<SymbolId>,
    pub line: u32,
    pub smoke: bool,
    pub smoke_suites: Vec<ImportRef>,
    pub body: TestBody,
}

impl FileFacts {
    pub fn is_empty(&self) -> bool {
        self.tests.is_empty() && self.classes.is_empty() && self.functions.is_empty()
    }
}

pub struct Class {
    pub constructor_properties: FxHashMap<String, usize>,
    pub params: FxHashMap<SymbolId, usize>,
    pub fields: FxHashMap<String, Value>,
    pub methods: FxHashMap<String, Option<Vec<Statement>>>,
}

pub enum Statement {
    Bind(BindingTarget, u32, Value),
    Call(u32, Value),
    Return(u32, Value),
    ReturnVoid,
    Throw(u32, Value),
    If {
        line: u32,
        condition: ContainerReferences,
        consequent: Vec<Statement>,
        alternate: Option<Vec<Statement>>,
    },
    Loop {
        line: u32,
        header: ContainerReferences,
        /// What a `for` loop's variables are drawn from.
        source: ContainerReferences,
        /// Binding introduced by `for...of` when elements are not provably plain literals.
        binding: Option<BindingTarget>,
        body: Vec<Statement>,
        non_empty: bool,
    },
    Switch {
        line: u32,
        discriminant: ContainerReferences,
        cases: Vec<SwitchCase>,
        has_default: bool,
    },
    Try {
        line: u32,
        block: Vec<Statement>,
        handler: Option<Vec<Statement>>,
        finalizer: Option<Vec<Statement>>,
    },
}

pub struct SwitchCase {
    pub test: ContainerReferences,
    pub body: Vec<Statement>,
    pub falls_through: bool,
}

pub enum TemplatePart {
    Text(Arc<str>),
    Substitution(Option<SymbolId>),
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum CallbackKind {
    #[default]
    Safe,
    Awaited,
    RequestSource,
    Response,
    Request,
    Dialog,
    Route,
    PendingOp,
    ImmediateOp,
}

impl CallbackKind {
    // Only a matching registration on a tracked page establishes the event type.
    pub(super) fn without_event(self) -> Self {
        match self {
            Self::RequestSource | Self::Response | Self::Request | Self::Dialog | Self::Route => {
                Self::ImmediateOp
            }
            other => other,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct CallbackParamUse {
    pub unawaited: bool,
    pub kind: CallbackKind,
    pub is_async: bool,
}

pub enum Value {
    Navigation(Box<NavigationCall>),
    UrlPredicate(SymbolId, ImportRef),
    NavigationStatus(SymbolId, SymbolId),
    RestItem(SymbolId, usize),
    Binding(SymbolId),
    Import(ImportRef),
    Dynamic(Option<ImportRef>),
    Fallback(SymbolId, Box<Value>),
    This,
    Boolean(bool),
    Text(Arc<str>),
    Number(f64),
    Member(Box<Value>, String),
    ConsoleLog(Arc<str>, Vec<Value>),
    Call(Box<Value>, Vec<Value>, bool),
    Await(Box<Value>),
    Spread(Box<Value>),
    Callback(ContainerReferences, CallbackParamUse),
    PromiseAll(Vec<Value>, bool),
    New(Box<Value>, Vec<Value>),
    Template(ContainerReferences, Vec<TemplatePart>),
    Container(Box<containers::ContainerFacts>),
    OpaqueFixture,
    Other,
}
pub struct NavigationCall {
    name: Arc<str>,
    pub callee: Value,
    pub args: Vec<Value>,
    destination: Option<usize>,
    awaited: bool,
}
