mod declarations;
mod loops;
mod patterns;
use super::hono::builders::{collect_constants, hoisted, lookup, Callable, Constants};
use crate::server_routes_extract::model::HonoExport;
pub(super) use loops::Values;
mod express;
use oxc_ast::ast::Expression;
use std::collections::HashMap;

#[derive(Clone)]
pub(super) enum ExpressPath {
    Literal(String),
    Imported(String),
    Unknown,
}

enum LocalValue {
    List(crate::server_routes_extract::lists::List),
    Iteration(Values),
    Text(String),
    SearchParams,
    MockHttp,
    Receiver(String),
    DynamicPath,
    Router,
    SavedCall(String),
    Factory(String),
    Endpoint(String, Vec<ExpressPath>),
    Required(String),
    AwaitedImport(String),
    Hono(usize),
    Function(Callable, Option<u32>),
    ReassignedBuilder,
    Unknown,
}

pub(super) struct ConstStringScopes {
    pub(super) constants: Constants,
    pending: HashMap<u32, Vec<(String, Values)>>,
    scopes: Vec<HashMap<String, LocalValue>>,
}

impl ConstStringScopes {
    pub(super) fn new(program: &oxc_ast::ast::Program<'_>) -> Self {
        Self {
            constants: collect_constants(&program.body),
            pending: HashMap::new(),
            scopes: vec![HashMap::new()],
        }
    }

    pub(super) fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }
    pub(super) fn pop_scope(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    fn lookup(&self, name: &str) -> Option<&LocalValue> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    pub(super) fn get(&self, name: &str) -> Option<String> {
        match self.lookup(name)? {
            LocalValue::Text(value) => Some(value.clone()),
            _ => None,
        }
    }

    pub(super) fn hoist_functions(&mut self, statements: &[oxc_ast::ast::Statement<'_>]) {
        // TypeScript puts the implementation last. Bind it first, keeping lone declarations.
        for function in statements.iter().rev().filter_map(hoisted) {
            if let Some(id) = &function.id {
                self.bind_function(id.name.as_str(), function);
            }
        }
    }

    pub(super) fn bind_function(&mut self, name: &str, function: &oxc_ast::ast::Function<'_>) {
        let constants = lookup(self.module_scope().then_some(&self.constants));
        if let Some(scope) = self.scopes.last_mut() {
            // Visiting a hoisted declaration does not execute another assignment.
            scope.entry(name.to_owned()).or_insert_with(|| {
                LocalValue::Function(
                    Callable::function(function, &constants),
                    Some(function.params.span.start),
                )
            });
        }
    }

    pub(super) fn callable_export(&self, name: &str) -> Option<&HonoExport> {
        match self.lookup(name)? {
            LocalValue::ReassignedBuilder => Some(&HonoExport::PathBuilder(None)),
            LocalValue::Function(Callable::Direct(value), _) => Some(value),
            LocalValue::Function(Callable::Factory(_), _) => Some(&HonoExport::Handler),
            _ => None,
        }
    }
    pub(super) fn bind_handler(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            let handler = Callable::Direct(HonoExport::Handler);
            scope.insert(name.to_owned(), LocalValue::Function(handler, None));
        }
    }
    pub(super) fn is_handler(&self, name: &str) -> bool {
        matches!(self.lookup(name), Some(LocalValue::Function(_, _)))
    }
    pub(super) fn is_unbound(&self, name: &str) -> bool {
        self.lookup(name).is_none()
    }

    pub(super) fn bind_hono(&mut self, name: &str, index: usize) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), LocalValue::Hono(index));
        }
    }

    pub(super) fn hono(&self, name: &str) -> Option<usize> {
        match self.lookup(name)? {
            LocalValue::Hono(index) => Some(*index),
            _ => None,
        }
    }

    // A local binding masks both imports and top-level function declarations.
    pub(super) fn shadows_module(&self, name: &str) -> bool {
        self.scopes
            .iter()
            .skip(1)
            .rev()
            .any(|scope| scope.contains_key(name))
    }

    pub(super) fn local_function(&self, name: &str) -> Option<String> {
        match self.lookup(name)? {
            LocalValue::Function(_, Some(start)) => Some(format!("plugin@{start}")),
            _ => None,
        }
    }

    pub(super) fn module_scope(&self) -> bool {
        self.scopes.len() == 1
    }

    pub(super) fn is_receiver(&self, name: &str) -> bool {
        name.starts_with("plugin@")
            || name.starts_with("callback@")
            || matches!(self.lookup(name), Some(LocalValue::Receiver(_)))
    }

    pub(super) fn receiver<'a>(&'a self, name: &'a str) -> &'a str {
        match self.lookup(name) {
            Some(LocalValue::Receiver(parent)) => parent,
            _ => name,
        }
    }

    pub(super) fn dynamic_path(&self, name: &str) -> bool {
        matches!(self.lookup(name), Some(LocalValue::DynamicPath))
    }

    pub(super) fn mark_router(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), LocalValue::Router);
        }
    }

    pub(super) fn is_router(&self, name: &str) -> bool {
        matches!(self.lookup(name), Some(LocalValue::Router))
    }

    pub(super) fn saved_call(&self, name: &str) -> Option<&str> {
        match self.lookup(name)? {
            LocalValue::SavedCall(callee) => Some(callee),
            _ => None,
        }
    }

    pub(super) fn bind_mock_http(&mut self, source: &str, imported: &str, name: &str) {
        if source != "msw" || !matches!(imported, "http" | "rest") {
            return;
        }
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), LocalValue::MockHttp);
        }
    }

    pub(super) fn is_non_router(&self, name: &str) -> bool {
        matches!(
            self.lookup(name),
            Some(LocalValue::SearchParams | LocalValue::MockHttp)
        )
    }
}
