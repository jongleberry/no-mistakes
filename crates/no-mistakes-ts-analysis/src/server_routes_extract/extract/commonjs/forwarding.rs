mod dispatch;
mod helper;
mod origin;

use super::super::helpers::{binding_name, binding_names};
use crate::server_routes_extract::model::FileFacts;
use helper::{Helper, Step};
use origin::Origin;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, CallExpression, Expression,
    FormalParameters, Function, Program, Statement, VariableDeclaration, VariableDeclarationKind,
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
    let mut calls = Calls {
        scopes: vec![Scope::default()],
        ..Calls::default()
    };
    for import in &facts.imports {
        calls.bind(import.local.clone(), Origin::module(import.source.clone()));
    }
    calls.visit_statements(&program.body);
    calls.in_handler = true;
    let value = program.body.iter().find_map(|statement| {
        let Statement::ExpressionStatement(stmt) = statement else {
            return None;
        };
        let Expression::AssignmentExpression(assign) = stmt.expression.get_inner_expression()
        else {
            return None;
        };
        (assign.span == export).then_some(&assign.right)
    });
    calls.follow(value.map(|expr| calls.origin(expr)).unwrap_or_default());
    calls.run();
    // A dynamic target still warrants a warning, even without a known child.
    calls.forwarded.then(|| calls.sources.into_iter().collect())
}

#[derive(Default)]
struct Scope<'a> {
    parent: Option<usize>,
    bindings: HashMap<String, Origin<'a>>,
}

#[derive(Default)]
struct Calls<'a> {
    scopes: Vec<Scope<'a>>,
    current: usize,
    pending: Vec<Step<'a>>,
    in_handler: bool,
    forwarded: bool,
    sources: BTreeSet<String>,
}

impl<'a> Calls<'a> {
    fn push_scope(&mut self) {
        let parent = Some(self.current);
        self.current = self.scopes.len();
        self.scopes.push(Scope {
            parent,
            ..Scope::default()
        });
    }

    fn bind(&mut self, name: String, origin: Origin<'a>) {
        self.scopes[self.current].bindings.insert(name, origin);
    }

    fn hoist(&mut self, statements: &'a [Statement<'a>]) {
        for statement in statements {
            if let Statement::FunctionDeclaration(func) = statement {
                if let Some(id) = &func.id {
                    self.bind(
                        id.name.to_string(),
                        Origin::Local(Helper::Function(func, self.current)),
                    );
                }
            }
        }
    }

    fn assign(&mut self, assign: &'a AssignmentExpression<'a>) {
        if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
            let origin = self.origin(&assign.right);
            let mut scope = Some(self.current);
            while let Some(index) = scope {
                let bindings = &mut self.scopes[index];
                if let Some(previous) = bindings.bindings.get_mut(id.name.as_str()) {
                    *previous = previous.clone().either(origin);
                    break;
                }
                scope = bindings.parent;
            }
        }
    }

    fn parameters(&mut self, params: &FormalParameters<'_>, request: bool) {
        for (index, param) in params.items.iter().enumerate() {
            for name in binding_names(&param.pattern) {
                let origin = match (request, index, binding_name(&param.pattern)) {
                    (true, 0, Some(_)) => Origin::Request,
                    (true, 1, Some(_)) => Origin::Response,
                    _ => Origin::Unknown,
                };
                self.bind(name, origin);
            }
        }
        if let Some(rest) = &params.rest {
            if let Some(name) = binding_name(&rest.rest.argument) {
                self.bind(
                    name,
                    if request && params.items.is_empty() {
                        Origin::Rest
                    } else {
                        Origin::Unknown
                    },
                );
            }
        }
    }

    fn variables(&mut self, vars: &'a VariableDeclaration<'a>) {
        for var in &vars.declarations {
            let origin = var
                .init
                .as_ref()
                .map(|expr| self.origin(expr))
                .unwrap_or_default();
            let origin = match origin {
                Origin::Local(_) if vars.kind != VariableDeclarationKind::Const => Origin::Unknown,
                other => other,
            };
            for name in binding_names(&var.id) {
                self.bind(name, origin.clone());
            }
        }
    }
}

impl<'a> Visit<'a> for Calls<'a> {
    fn enter_scope(&mut self, _: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        self.push_scope();
    }

    fn leave_scope(&mut self) {
        self.current = self.scopes[self.current].parent.unwrap_or_default();
    }

    fn visit_statements(&mut self, statements: &oxc_allocator::ArenaVec<'a, Statement<'a>>) {
        self.hoist(self.alloc(statements).as_slice());
        walk::walk_statements(self, statements);
    }

    fn visit_assignment_expression(&mut self, assign: &AssignmentExpression<'a>) {
        self.assign(self.alloc(assign));
        walk::walk_assignment_expression(self, assign);
    }

    // Dispatch schedules reachable bodies with their defining scope.
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_variable_declaration(&mut self, vars: &VariableDeclaration<'a>) {
        self.variables(self.alloc(vars));
        walk::walk_variable_declaration(self, vars);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.in_handler {
            self.dispatch(self.alloc(call));
        }
        walk::walk_call_expression(self, call);
    }
}
