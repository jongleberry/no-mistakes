mod origin;

use super::super::helpers::{binding_name, binding_names};
use crate::server_routes_extract::model::FileFacts;
use origin::Origin;
use oxc_ast::ast::{
    CallExpression, Expression, FormalParameters, Function, Program, Statement,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};

pub(super) fn sources<'a>(
    program: &'a Program<'a>,
    export: oxc_span::Span,
    facts: &FileFacts,
) -> Option<Vec<String>> {
    let mut calls = Calls::default();
    for import in &facts.imports {
        calls
            .bindings
            .insert(import.local.clone(), Origin::module(import.source.clone()));
    }
    let mut value = None;
    let mut declaration = None;
    let name = facts.commonjs_export.as_deref();
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(vars) => {
                for var in &vars.declarations {
                    calls.bind(var, vars.kind);
                    if name.is_some() && binding_name(&var.id).as_deref() == name {
                        value = var.init.as_ref().map(Expression::get_inner_expression);
                    }
                }
            }
            Statement::ExpressionStatement(stmt) if name.is_none() => {
                if let Expression::AssignmentExpression(assign) =
                    stmt.expression.get_inner_expression()
                {
                    if assign.span == export {
                        value = Some(assign.right.get_inner_expression());
                    }
                }
            }
            Statement::FunctionDeclaration(func)
                if func
                    .id
                    .as_ref()
                    .is_some_and(|id| Some(id.name.as_str()) == name) =>
            {
                declaration = Some(func.as_ref());
            }
            _ => {}
        }
    }
    match value {
        Some(Expression::ArrowFunctionExpression(arrow)) => {
            calls.parameters(&arrow.params);
            calls.visit_arrow_function_body(&arrow.body);
        }
        Some(Expression::FunctionExpression(func)) => calls.function(func),
        _ => {
            if let Some(func) = declaration {
                calls.function(func);
            }
        }
    }
    // A dynamic target still warrants a warning, even without a known child.
    calls.forwarded.then(|| calls.sources.into_iter().collect())
}

#[derive(Default)]
struct Calls {
    bindings: HashMap<String, Origin>,
    scopes: Vec<HashMap<String, Origin>>,
    forwarded: bool,
    sources: BTreeSet<String>,
}

impl Calls {
    fn function<'a>(&mut self, func: &'a Function<'a>) {
        if let Some(body) = &func.body {
            self.parameters(&func.params);
            self.visit_function_body(body);
        }
    }

    fn parameters(&mut self, params: &FormalParameters<'_>) {
        for (index, param) in params.items.iter().enumerate() {
            for name in binding_names(&param.pattern) {
                let origin = match (index, binding_name(&param.pattern)) {
                    (0, Some(_)) => Origin::Request,
                    (1, Some(_)) => Origin::Response,
                    _ => Origin::Unknown,
                };
                self.bindings.insert(name, origin);
            }
        }
    }

    fn bind(&mut self, var: &VariableDeclarator<'_>, kind: VariableDeclarationKind) {
        let origin = var
            .init
            .as_ref()
            .map(|expr| self.origin(expr))
            .unwrap_or_default();
        let origin = match origin {
            Origin::LocalFunction if kind != VariableDeclarationKind::Const => Origin::Unknown,
            other => other,
        };
        for name in binding_names(&var.id) {
            self.bindings.insert(name, origin.clone());
        }
    }

    fn forwards_request(&self, call: &CallExpression<'_>) -> bool {
        let [first, second, ..] = call.arguments.as_slice() else {
            return false;
        };
        first
            .as_expression()
            .is_some_and(|arg| matches!(self.origin(arg), Origin::Request))
            && second
                .as_expression()
                .is_some_and(|arg| matches!(self.origin(arg), Origin::Response))
    }
}

impl<'a> Visit<'a> for Calls {
    fn enter_scope(&mut self, _: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        self.scopes.push(std::mem::take(&mut self.bindings));
    }

    fn leave_scope(&mut self) {
        self.bindings = self.scopes.pop().unwrap_or_default();
    }

    fn visit_formal_parameters(&mut self, params: &FormalParameters<'a>) {
        // Nested function parameters can hide a captured binding.
        for param in &params.items {
            for name in binding_names(&param.pattern) {
                self.bindings.insert(name, Origin::Unknown);
            }
        }
        walk::walk_formal_parameters(self, params);
    }

    fn visit_variable_declaration(&mut self, vars: &VariableDeclaration<'a>) {
        for var in &vars.declarations {
            self.bind(var, vars.kind);
            self.visit_variable_declarator(var);
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.forwards_request(call) {
            let origin = self.origin(&call.callee);
            self.forwarded |= !matches!(origin, Origin::LocalFunction);
            if let Origin::Modules(sources) = origin {
                self.sources.extend(sources);
            }
        }
        walk::walk_call_expression(self, call);
    }
}
