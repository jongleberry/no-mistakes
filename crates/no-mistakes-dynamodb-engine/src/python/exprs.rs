use super::bindings::{self, Binding, Scope};
use super::operations::{build_operation, op_kind, LoopState};
use super::{syntax, Walker};
use ruff_python_ast::visitor::{self, Visitor};
use ruff_python_ast::{Comprehension, Expr, ExprCall};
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
        match expr {
            Expr::ListComp(c) => {
                self.walk_comprehension(&c.generators, [c.elt.as_ref()]);
                return;
            }
            Expr::SetComp(c) => {
                self.walk_comprehension(&c.generators, [c.elt.as_ref()]);
                return;
            }
            Expr::Generator(c) => {
                self.walk_comprehension(&c.generators, [c.elt.as_ref()]);
                return;
            }
            Expr::DictComp(c) => {
                self.walk_comprehension(
                    &c.generators,
                    c.key.as_deref().into_iter().chain([c.value.as_ref()]),
                );
                return;
            }
            Expr::Name(name) => {
                if let Some(Binding::PageIterator(op_idx)) = self.scope.get(name.id.as_str()) {
                    self.walker.taint_page_iter(*op_idx);
                }
            }
            Expr::Call(call) => self.check_call(call),
            _ => {}
        }
        visitor::walk_expr(self, expr);
    }
}

impl ExprWalker<'_, '_> {
    fn walk_comprehension<'a>(
        &mut self,
        generators: &'a [Comprehension],
        elts: impl IntoIterator<Item = &'a Expr>,
    ) {
        let prev = self.walker.loop_state;
        let mut inner = self.scope.clone();
        for (idx, gen) in generators.iter().enumerate() {
            if idx > 0 {
                self.walker.loop_state = LoopState::For;
            }
            walk_expr(self.walker, &gen.iter, &inner);
            bindings::hide_target(&gen.target, &mut inner);
            self.walker.loop_state = LoopState::For;
            for cond in &gen.ifs {
                walk_expr(self.walker, cond, &inner);
            }
        }
        self.walker.loop_state = LoopState::For;
        for elt in elts {
            walk_expr(self.walker, elt, &inner);
        }
        self.walker.loop_state = prev;
    }

    fn check_call(&mut self, call: &ExprCall) {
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
            if let Binding::Paginator(kind) = binding {
                if method == "paginate" {
                    self.walker.record_paginate(call, kind, self.scope, true);
                    return;
                }
            }
            if binding == Binding::Client && method == "get_paginator" {
                let op =
                    syntax::pos_or_kwarg(call, 0, "operation_name").and_then(syntax::str_literal);
                if op.is_none() {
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
        if syntax::DYNAMO_METHODS.contains(&method) && syntax::is_dynamodb_kwarg(method, call) {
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
