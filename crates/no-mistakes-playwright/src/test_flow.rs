use crate::schema::ImportRef;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;

mod classes;
mod containers;
pub mod evaluate;
mod extract;
mod functions;
mod syntax;
mod tags;
pub use containers::{ContainerFacts, ContainerReferences, Trial};
pub use extract::collect;

#[derive(Default)]
pub struct FileFacts {
    pub tests: Vec<Test>,
    pub classes: FxHashMap<String, Class>,
    pub const_strings: FxHashMap<SymbolId, std::sync::Arc<str>>,
    /// Top-level functions by local name, or `default` for an anonymous export.
    pub functions: FxHashMap<std::sync::Arc<str>, Result<Function, &'static str>>,
    /// Binding names, and whether the binding is top-level.
    pub names: FxHashMap<SymbolId, (std::sync::Arc<str>, bool)>,
}

pub struct Function {
    pub params: Vec<Param>,
    pub body: Vec<Statement>,
}

pub enum Param {
    Name(SymbolId, Option<Value>),
    Object(Vec<(std::sync::Arc<str>, SymbolId, Option<Value>)>),
}

pub struct Test {
    pub registrar: ImportRef,
    pub registrar_factory: bool,
    pub page: Option<SymbolId>,
    pub context: Option<SymbolId>,
    pub line: u32,
    pub smoke: bool,
    pub smoke_suites: Vec<ImportRef>,
    pub body: Option<Vec<Statement>>,
    pub opaque_callback: bool,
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
    Bind(SymbolId, u32, Value),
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
        body: Vec<Statement>,
    },
    Switch {
        line: u32,
        discriminant: ContainerReferences,
        cases: Vec<SwitchCase>,
        has_default: bool,
    },
    Try {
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
    Text(std::sync::Arc<str>),
    Substitution(Option<SymbolId>),
}

pub enum Value {
    Binding(SymbolId),
    Import(ImportRef),
    This,
    Boolean(bool),
    Text(std::sync::Arc<str>),
    Number(f64),
    Member(Box<Value>, String),
    Call(Box<Value>, Vec<Value>, bool),
    New(Option<ImportRef>, Vec<Value>),
    Template(ContainerReferences, Vec<TemplatePart>),
    Container(containers::ContainerFacts),
    Other,
}

pub const ACTIONS: &[&str] = &[
    "check",
    "clear",
    "click",
    "dblclick",
    "dragAndDrop",
    "dragTo",
    "fill",
    "hover",
    "press",
    "pressSequentially",
    "setChecked",
    "setInputFiles",
    "selectOption",
    "tap",
    "type",
    "uncheck",
];
pub const LOCATORS: &[&str] = &[
    "locator",
    "getByAltText",
    "getByLabel",
    "getByPlaceholder",
    "getByRole",
    "getByTestId",
    "getByText",
    "getByTitle",
    "filter",
    "first",
    "last",
    "nth",
];
pub const MATCHERS: &[&str] = &[
    "toBeAttached",
    "toBeChecked",
    "toBeDisabled",
    "toBeEditable",
    "toBeEmpty",
    "toBeEnabled",
    "toBeFocused",
    "toBeHidden",
    "toBeInViewport",
    "toBeVisible",
    "toContainClass",
    "toContainText",
    "toHaveAccessibleDescription",
    "toHaveAccessibleErrorMessage",
    "toHaveAccessibleName",
    "toHaveAttribute",
    "toHaveClass",
    "toHaveCount",
    "toHaveCSS",
    "toHaveId",
    "toHaveJSProperty",
    "toHaveRole",
    "toHaveText",
    "toHaveValue",
    "toHaveValues",
    "toMatchAriaSnapshot",
];
