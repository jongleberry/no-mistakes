use super::helpers::{binding_names, const_string};
use crate::ts_resources::assignment_targets::assignment_target_names;
use oxc_ast::ast::{AssignmentTarget, BindingPattern, Expression, FormalParameters};
use std::collections::HashMap;

pub(super) struct ConstStringScopes {
    scopes: Vec<HashMap<String, Option<String>>>,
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

    pub(super) fn get(&self, name: &str) -> Option<String> {
        for scope in self.scopes.iter().rev() {
            if let Some(value) = scope.get(name) {
                return value.clone();
            }
        }
        None
    }

    pub(super) fn define(&mut self, name: String, value: String) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, Some(value));
        }
    }

    pub(super) fn clear_binding(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), None);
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
        let value = init.and_then(const_string);
        match (pattern, value) {
            (BindingPattern::BindingIdentifier(id), Some(value)) => {
                self.define(id.name.to_string(), value);
            }
            (BindingPattern::ObjectPattern(_), Some(value)) => {
                for name in binding_names(pattern) {
                    self.define(name, value.clone());
                }
            }
            _ => self.clear_pattern(pattern),
        }
    }

    fn clear_reassigned(&mut self, name: &str) {
        if let Some(scope) = self
            .scopes
            .iter_mut()
            .rev()
            .find(|scope| scope.contains_key(name))
        {
            scope.insert(name.to_string(), None);
        } else {
            self.clear_binding(name);
        }
    }
}
