use super::helpers::{binding_name, binding_names, const_string};
use crate::server_routes_extract::model::HonoExport;
use crate::ts_resources::assignment_targets::assignment_target_names;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression, FormalParameters};
use std::collections::HashMap;

enum LocalValue {
    Text(String),
    SearchParams,
    Receiver(String),
    Hono(usize),
    Function(HonoExport),
    Unknown,
}

pub(super) struct ConstStringScopes {
    scopes: Vec<HashMap<String, LocalValue>>,
}

impl Default for ConstStringScopes {
    fn default() -> Self {
        Self {
            scopes: vec![HashMap::new()],
        }
    }
}

impl ConstStringScopes {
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
        for statement in statements {
            if let oxc_ast::ast::Statement::FunctionDeclaration(function) = statement {
                if let Some(id) = &function.id {
                    self.bind_function(id.name.as_str(), function);
                }
            }
        }
    }

    pub(super) fn bind_function(&mut self, name: &str, function: &oxc_ast::ast::Function<'_>) {
        if let Some(scope) = self.scopes.last_mut() {
            let value = LocalValue::Function(HonoExport::from_function(function));
            scope.insert(name.to_owned(), value);
        }
    }

    pub(super) fn function(&self, name: &str) -> Option<&HonoExport> {
        match self.lookup(name)? {
            LocalValue::Function(value) => Some(value),
            _ => None,
        }
    }

    pub(super) fn bind_handler(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_owned(), LocalValue::Function(HonoExport::Handler));
        }
    }

    pub(super) fn is_handler(&self, name: &str) -> bool {
        self.function(name).is_some()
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

    pub(super) fn receiver<'a>(&'a self, name: &'a str) -> &'a str {
        match self.lookup(name) {
            Some(LocalValue::Receiver(parent)) => parent,
            _ => name,
        }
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
        let first = params.items.first().and_then(|p| binding_name(&p.pattern));
        if let (Some(scope), Some(name)) = (self.scopes.last_mut(), first) {
            scope.insert(name.clone(), LocalValue::Receiver(name));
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
        let value = match init.map(Expression::get_inner_expression) {
            Some(Expression::FunctionExpression(function)) => {
                LocalValue::Function(HonoExport::from_function(function))
            }
            Some(Expression::ArrowFunctionExpression(arrow)) => {
                LocalValue::Function(HonoExport::from_arrow(arrow))
            }
            Some(Expression::NewExpression(new)) if matches!(&new.callee, Expression::Identifier(ctor) if ctor.name == "URLSearchParams") => {
                LocalValue::SearchParams
            }
            Some(Expression::CallExpression(call)) => match &call.callee {
                Expression::StaticMemberExpression(m) if m.property.name == "withTypeProvider" => {
                    let Some(parent) = super::helpers::object_identifier(&m.object) else {
                        return self.clear_pattern(pattern);
                    };
                    LocalValue::Receiver(self.receiver(&parent).to_owned())
                }
                _ => LocalValue::Unknown,
            },
            Some(Expression::Identifier(parent)) => match self.lookup(parent.name.as_str()) {
                Some(LocalValue::Receiver(name)) => LocalValue::Receiver(name.clone()),
                _ => LocalValue::Unknown,
            },
            _ => init
                .and_then(const_string)
                .map_or(LocalValue::Unknown, LocalValue::Text),
        };
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(id.name.to_string(), value);
        }
    }

    fn clear_reassigned(&mut self, name: &str) {
        if let Some(scope) = self
            .scopes
            .iter_mut()
            .rev()
            .find(|scope| scope.contains_key(name))
        {
            scope.insert(name.to_string(), LocalValue::Unknown);
        } else {
            self.clear_binding(name);
        }
    }
}
