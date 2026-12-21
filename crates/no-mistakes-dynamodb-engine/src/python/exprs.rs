use super::bindings::{self, Binding, Scope};
use super::operations::{build_operation, op_kind};
use super::{paginator, syntax, Walker};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Expr, ExprCall};
use ruff_text_size::Ranged;

pub(super) fn walk_expr(walker: &mut Walker<'_>, expr: &Expr, scope: &Scope) {
    let mut visitor = ExprWalker { walker, scope };
    visitor.visit_expr(expr);
}

struct ExprWalker<'a, 'b> {
    walker: &'a mut Walker<'b>,
    scope: &'a Scope,
}

impl<'ast> Visitor<'ast> for ExprWalker<'_, '_> {
    fn visit_expr(&mut self, expr: &'ast Expr) {
        if let Expr::Call(call) = expr {
            self.check_call(call);
        }
        visitor::walk_expr(self, expr);
    }
}

impl ExprWalker<'_, '_> {
    fn check_call(&mut self, call: &ExprCall) {
        if let Expr::Name(name) = call.func.as_ref() {
            if name.id.as_str() == "list" && call.arguments.args.len() == 1 {
                if let Some((kind, pcall)) =
                    paginator::paginate_call(&call.arguments.args[0], self.scope)
                {
                    self.walker.record_paginate(pcall, kind, self.scope, true);
                    return;
                }
            }
        }
        if self
            .walker
            .handled_paginates
            .contains(&call.range().start().to_u32())
        {
            return;
        }
        let Expr::Attribute(attr) = call.func.as_ref() else {
            return;
        };
        let method = attr.attr.as_str();
        if let Some(binding) = bindings::resolve_expr(&attr.value, self.scope) {
            if let Some(kind) = op_kind(&binding, method) {
                let bound_table = match binding {
                    Binding::Table(table) => Some(table),
                    _ => None,
                };
                match build_operation(
                    self.walker.file,
                    self.walker.source,
                    call,
                    kind,
                    bound_table,
                    self.scope,
                    self.walker.loop_state,
                ) {
                    Some(mut op) => {
                        super::retry::apply(self.walker.retry, call, &mut op);
                        self.walker.facts.operations.push(op);
                    }
                    None => self
                        .walker
                        .facts
                        .unresolved_send_lines
                        .push(syntax::line_number(
                            self.walker.source,
                            call.range().start().to_u32(),
                        )),
                }
                return;
            }
            if binding == Binding::Client && method == "get_paginator" {
                let op =
                    syntax::pos_or_kwarg(call, 0, "operation_name").and_then(syntax::str_literal);
                if !matches!(op.as_deref(), Some("scan" | "query")) {
                    self.walker
                        .facts
                        .unresolved_send_lines
                        .push(syntax::line_number(
                            self.walker.source,
                            call.range().start().to_u32(),
                        ));
                }
                return;
            }
        }
        if syntax::DYNAMO_METHODS.contains(&method) && syntax::is_dynamodb_kwarg(call) {
            self.walker
                .facts
                .unresolved_send_lines
                .push(syntax::line_number(
                    self.walker.source,
                    call.range().start().to_u32(),
                ));
        }
    }
}
