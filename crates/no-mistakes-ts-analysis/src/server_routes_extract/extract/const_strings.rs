use super::helpers::{binding_names, const_string};
use super::hono::builders::{collect_constants, hoisted, lookup, Callable, Constants};
use crate::server_routes_extract::model::HonoExport;
use crate::ts_resources::assignment_targets::assignment_target_names;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression, FormalParameters};
use std::collections::HashMap;

enum LocalValue {
    Text(String),
    SearchParams,
    Call,
    Hono(usize),
    Function(Callable),
    ReassignedBuilder,
    Unknown,
}

pub(super) struct ConstStringScopes {
    constants: Constants,
    scopes: Vec<HashMap<String, LocalValue>>,
}

impl ConstStringScopes {
    pub(super) fn new(program: &oxc_ast::ast::Program<'_>) -> Self {
        Self {
            constants: collect_constants(&program.body),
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
            scope
                .entry(name.to_owned())
                .or_insert_with(|| LocalValue::Function(Callable::function(function, &constants)));
        }
    }

    pub(super) fn callable_export(&self, name: &str) -> Option<&HonoExport> {
        match self.lookup(name)? {
            LocalValue::ReassignedBuilder => Some(&HonoExport::PathBuilder(None)),
            LocalValue::Function(Callable::Direct(value)) => Some(value),
            LocalValue::Function(Callable::Factory(_)) => Some(&HonoExport::Handler),
            _ => None,
        }
    }
    pub(super) fn bind_handler(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            let handler = Callable::Direct(HonoExport::Handler);
            scope.insert(name.to_owned(), LocalValue::Function(handler));
        }
    }
    pub(super) fn is_handler(&self, name: &str) -> bool {
        matches!(self.lookup(name), Some(LocalValue::Function(_)))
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

    pub(super) fn module_scope(&self) -> bool {
        self.scopes.len() == 1
    }

    pub(super) fn call_result(&self, name: &str) -> bool {
        matches!(self.lookup(name), Some(LocalValue::Call))
    }
    pub(super) fn is_search_params(&self, name: &str) -> bool {
        matches!(self.lookup(name), Some(LocalValue::SearchParams))
    }

    pub(super) fn clear_binding(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), LocalValue::Unknown);
        }
    }
    pub(super) fn clear_pattern(&mut self, pattern: &BindingPattern<'_>) {
        for name in binding_names(pattern) {
            self.clear_binding(&name);
        }
    }
    pub(super) fn clear_params(&mut self, params: &FormalParameters<'_>) {
        for param in &params.items {
            self.clear_pattern(&param.pattern);
        }
        if let Some(rest) = &params.rest {
            self.clear_pattern(&rest.rest.argument);
        }
    }

    pub(super) fn clear_assignment_target(&mut self, target: &AssignmentTarget<'_>) {
        for name in assignment_target_names(target) {
            self.clear_reassigned(&name);
        }
    }

    pub(super) fn record_declarator(
        &mut self,
        pattern: &BindingPattern<'_>,
        init: Option<&Expression<'_>>,
    ) {
        let BindingPattern::BindingIdentifier(id) = pattern else {
            return self.clear_pattern(pattern);
        };
        let constants = lookup(self.module_scope().then_some(&self.constants));
        let value = match init.map(Expression::get_inner_expression) {
            Some(Expression::FunctionExpression(function)) => {
                LocalValue::Function(Callable::function(function, &constants))
            }
            Some(Expression::ArrowFunctionExpression(arrow)) => {
                LocalValue::Function(Callable::arrow(arrow, &constants))
            }
            Some(Expression::CallExpression(call)) => match call.callee.get_inner_expression() {
                Expression::Identifier(id) => match self.lookup(id.name.as_str()) {
                    Some(LocalValue::Function(Callable::Factory(value))) => {
                        LocalValue::Function(Callable::Direct(value.clone()))
                    }
                    Some(LocalValue::Function(Callable::Direct(HonoExport::PathBuilder(_)))) => {
                        LocalValue::Unknown
                    }
                    _ => LocalValue::Call,
                },
                _ => LocalValue::Call,
            },
            Some(Expression::NewExpression(new)) if matches!(&new.callee, Expression::Identifier(ctor) if ctor.name == "URLSearchParams") => {
                LocalValue::SearchParams
            }
            _ => init
                .and_then(const_string)
                .map_or(LocalValue::Unknown, LocalValue::Text),
        };
        if let Some(scope) = self.scopes.last_mut() {
            // A bare var redeclaration does not assign over a hoisted function.
            if init.is_some() || !scope.contains_key(id.name.as_str()) {
                scope.insert(id.name.to_string(), value);
            }
        }
    }

    fn clear_reassigned(&mut self, name: &str) {
        if let Some(value) = self
            .scopes
            .iter_mut()
            .rev()
            .find_map(|scope| scope.get_mut(name))
        {
            // A call still needs a path warning, but the binding may no longer be callable.
            *value = match value {
                LocalValue::Function(Callable::Direct(HonoExport::PathBuilder(_)))
                | LocalValue::ReassignedBuilder => LocalValue::ReassignedBuilder,
                _ => LocalValue::Unknown,
            };
        } else {
            self.clear_binding(name);
        }
    }
}
