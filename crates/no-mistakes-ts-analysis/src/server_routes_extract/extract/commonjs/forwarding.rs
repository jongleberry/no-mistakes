use super::super::helpers::{binding_name, binding_names};
use super::server_module_from_require;
use crate::server_routes_extract::model::FileFacts;
use oxc_ast::ast::{
    CallExpression, Expression, FormalParameters, Function, Program, Statement, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::HashMap;

pub(super) fn sources<'a>(
    program: &'a Program<'a>,
    export: oxc_span::Span,
    facts: &FileFacts,
) -> Vec<String> {
    let mut calls = Calls::default();
    for import in &facts.imports {
        calls
            .modules
            .insert(import.local.clone(), import.source.clone());
    }
    let mut value = None;
    let mut declaration = None;
    let name = facts.commonjs_export.as_deref();
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(vars) => {
                for var in &vars.declarations {
                    calls.bind(var);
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
    calls.sources
}

#[derive(Default)]
struct Calls {
    modules: HashMap<String, String>,
    parameters: Option<(String, String)>,
    sources: Vec<String>,
}

impl Calls {
    fn function<'a>(&mut self, func: &'a Function<'a>) {
        if let Some(body) = &func.body {
            self.parameters(&func.params);
            self.visit_function_body(body);
        }
    }

    fn parameters(&mut self, params: &FormalParameters<'_>) {
        for param in &params.items {
            for name in binding_names(&param.pattern) {
                self.modules.remove(&name);
            }
        }
        if let [req, res, ..] = params.items.as_slice() {
            self.parameters = binding_name(&req.pattern).zip(binding_name(&res.pattern));
        }
    }

    fn bind(&mut self, var: &VariableDeclarator<'_>) {
        let source = var.init.as_ref().and_then(server_module_from_require);
        for name in binding_names(&var.id) {
            if let Some(source) = &source {
                self.modules.insert(name, source.to_string());
            } else {
                self.modules.remove(&name);
            }
        }
    }

    fn forwarded(&self, call: &CallExpression<'_>) -> Option<String> {
        let (req, res) = self.parameters.as_ref()?;
        let [first, second, ..] = call.arguments.as_slice() else {
            return None;
        };
        if !first.as_expression()?.is_specific_id(req.as_str())
            || !second.as_expression()?.is_specific_id(res.as_str())
        {
            return None;
        }
        let callee = call.callee.get_inner_expression();
        let target = callee
            .as_member_expression()
            .map_or(callee, |member| member.object());
        if let Some(id) = target.get_identifier_reference() {
            return self.modules.get(id.name.as_str()).cloned();
        }
        server_module_from_require(target).map(|source| source.into_owned())
    }
}

impl<'a> Visit<'a> for Calls {
    fn visit_variable_declarator(&mut self, var: &VariableDeclarator<'a>) {
        self.bind(var);
        walk::walk_variable_declarator(self, var);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(source) = self.forwarded(call) {
            self.sources.push(source);
        }
        walk::walk_call_expression(self, call);
    }
}
