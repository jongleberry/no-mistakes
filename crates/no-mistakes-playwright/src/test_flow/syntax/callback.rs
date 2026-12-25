use super::patterns::{collect_binding_symbols, collect_param_symbols};
use no_mistakes_ts_facts::fx::FxHashSet;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionBody, AwaitExpression, CallExpression,
    Expression, ObjectPropertyKind, ReturnStatement, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Semantic, SymbolId};

pub(super) fn uses_own_param(
    expr: &Expression<'_>,
    semantic: &Semantic<'_>,
    call_awaited: bool,
) -> bool {
    let (is_async, params, arrow_body, fn_body) = match expr.get_inner_expression() {
        Expression::ArrowFunctionExpression(arrow) => {
            (arrow.r#async, &arrow.params, Some(&arrow.body), None)
        }
        Expression::FunctionExpression(func) => {
            (func.r#async, &func.params, None, func.body.as_ref())
        }
        _ => return false,
    };
    let symbols = collect_param_symbols(params, semantic);
    if symbols.is_empty() {
        return false;
    }
    let mut finder = CallbackParamFinder {
        semantic,
        tracked: symbols.into_iter().collect(),
        is_async,
        call_awaited,
        await_depth: 0,
        return_depth: 0,
        found: false,
    };
    match (arrow_body, fn_body) {
        (Some(ArrowFunctionBody::FunctionBody(body)), _) | (_, Some(body)) => {
            finder.visit_function_body(body);
        }
        (Some(other), _) => {
            if let Some(expr) = other.as_expression() {
                finder.return_depth += 1;
                finder.visit_expression(expr);
                finder.return_depth -= 1;
            }
        }
        _ => {}
    }
    finder.found
}

fn is_page_producer(method: &str) -> bool {
    matches!(
        method,
        "newPage"
            | "newContext"
            | "waitForEvent"
            | "pages"
            | "contexts"
            | "opener"
            | "page"
            | "context"
            | "mainFrame"
            | "frame"
            | "frames"
    )
}

fn is_console_call(call: &CallExpression<'_>) -> bool {
    matches!(
        call.callee.get_inner_expression(),
        Expression::StaticMemberExpression(member)
            if matches!(
                member.object.get_inner_expression(),
                Expression::Identifier(id) if id.name == "console"
            )
    )
}

struct CallbackParamFinder<'a, 'ast> {
    semantic: &'a Semantic<'ast>,
    tracked: FxHashSet<SymbolId>,
    is_async: bool,
    call_awaited: bool,
    await_depth: usize,
    return_depth: usize,
    found: bool,
}

impl CallbackParamFinder<'_, '_> {
    fn expr_tracks_handle(&self, expr: &Expression<'_>) -> bool {
        let mut current = expr.get_inner_expression();
        while let Expression::AwaitExpression(awaited) = current {
            current = awaited.argument.get_inner_expression();
        }
        match current {
            Expression::Identifier(id) => id
                .reference_id
                .get()
                .and_then(|ref_id| self.semantic.scoping().get_reference(ref_id).symbol_id())
                .is_some_and(|sym| self.tracked.contains(&sym)),
            Expression::StaticMemberExpression(member) => self.expr_tracks_handle(&member.object),
            Expression::ComputedMemberExpression(member) => self.expr_tracks_handle(&member.object),
            Expression::CallExpression(call) => {
                let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression()
                else {
                    return false;
                };
                is_page_producer(member.property.name.as_str())
                    && self.expr_tracks_handle(&member.object)
            }
            Expression::ArrayExpression(array) => array.elements.iter().any(|el| match el {
                ArrayExpressionElement::SpreadElement(spread) => {
                    self.expr_tracks_handle(&spread.argument)
                }
                _ => el
                    .as_expression()
                    .is_some_and(|inner| self.expr_tracks_handle(inner)),
            }),
            Expression::ObjectExpression(object) => {
                object.properties.iter().any(|prop| match prop {
                    ObjectPropertyKind::ObjectProperty(prop) => {
                        self.expr_tracks_handle(&prop.value)
                    }
                    ObjectPropertyKind::SpreadProperty(prop) => {
                        self.expr_tracks_handle(&prop.argument)
                    }
                    ObjectPropertyKind::MethodProperty(_) => false,
                })
            }
            Expression::ConditionalExpression(choice) => {
                self.expr_tracks_handle(&choice.consequent)
                    || self.expr_tracks_handle(&choice.alternate)
            }
            Expression::LogicalExpression(logical) => {
                self.expr_tracks_handle(&logical.left) || self.expr_tracks_handle(&logical.right)
            }
            _ => false,
        }
    }

    fn arg_tracks_handle(&self, arg: &Argument<'_>) -> bool {
        match arg {
            Argument::SpreadElement(spread) => self.expr_tracks_handle(&spread.argument),
            _ => arg
                .as_expression()
                .is_some_and(|expr| self.expr_tracks_handle(expr)),
        }
    }
}

impl<'ast> Visit<'ast> for CallbackParamFinder<'_, 'ast> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'ast>) {
        if let Some(init) = &decl.init {
            if self.expr_tracks_handle(init) {
                self.tracked
                    .extend(collect_binding_symbols(&decl.id, self.semantic));
            }
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_await_expression(&mut self, expr: &AwaitExpression<'ast>) {
        self.await_depth += 1;
        walk::walk_await_expression(self, expr);
        self.await_depth -= 1;
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'ast>) {
        self.return_depth += 1;
        walk::walk_return_statement(self, stmt);
        self.return_depth -= 1;
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'ast>) {
        if let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() {
            if matches!(member.property.name.as_str(), "goto" | "reload")
                && self.expr_tracks_handle(&member.object)
            {
                self.found = true;
            }
        }
        let may_be_async = self.await_depth > 0
            || (self.is_async && !is_console_call(call))
            || (self.call_awaited && self.return_depth > 0);
        if may_be_async && call.arguments.iter().any(|arg| self.arg_tracks_handle(arg)) {
            self.found = true;
        }
        walk::walk_call_expression(self, call);
    }
}
