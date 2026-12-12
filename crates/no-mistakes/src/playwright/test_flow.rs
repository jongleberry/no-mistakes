use crate::codebase::testing_analysis::reliability::playwright_provenance::ImportRef;
use crate::fx::FxHashMap;
use oxc_semantic::SymbolId;

mod classes;
mod containers;
mod extract;
mod syntax;
mod tags;
pub(crate) use containers::{ContainerFacts, ContainerReferences, Trial};
pub(crate) use extract::collect;

#[derive(Default)]
pub(crate) struct FileFacts {
    pub tests: Vec<Test>,
    pub classes: FxHashMap<String, Class>,
}

pub(crate) struct Test {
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
    pub(crate) fn is_empty(&self) -> bool {
        self.tests.is_empty() && self.classes.is_empty()
    }
}

pub(crate) struct Class {
    pub constructor_properties: FxHashMap<String, usize>,
    pub params: FxHashMap<SymbolId, usize>,
    pub fields: FxHashMap<String, Value>,
    pub methods: FxHashMap<String, Option<Vec<Statement>>>,
}

pub(crate) enum Statement {
    Bind(SymbolId, u32, Value),
    Call(u32, Value),
    Return(u32, Value),
}

pub(crate) enum Value {
    Binding(SymbolId),
    Import(ImportRef),
    This,
    Boolean(bool),
    Text(std::sync::Arc<str>),
    Number(f64),
    Member(Box<Value>, String),
    Call(Box<Value>, Vec<Value>, bool),
    New(Option<ImportRef>, Vec<Value>),
    Template(ContainerReferences),
    Container(containers::ContainerFacts),
    Other,
}

pub(crate) const ACTIONS: &[&str] = &[
    "check",
    "click",
    "dblclick",
    "dragAndDrop",
    "dragTo",
    "fill",
    "press",
    "pressSequentially",
    "setInputFiles",
    "selectOption",
    "tap",
    "type",
    "uncheck",
];
pub(crate) const LOCATORS: &[&str] = &[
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
pub(crate) const MATCHERS: &[&str] = &[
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
