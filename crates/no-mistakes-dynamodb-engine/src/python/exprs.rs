use super::bindings::{self, Binding, Scope};
use super::operations::{build_operation, op_kind, LoopState};
use super::scope_flow::{as_comprehension, classify_expr, ExprKind};
use super::{syntax, uncertain, Walker};

use ruff_python_ast::{Comprehension, Expr, ExprCall, ExprContext};
use ruff_text_size::{Ranged, TextSize};

pub(super) fn walk_expr(walker: &mut Walker<'_>, expr: &Expr, scope: &Scope) {
    inspect_expr(walker, expr, &mut scope.clone(), false);
}

pub(super) fn inspect_expr(
    walker: &mut Walker<'_>,
    expr: &Expr,
    scope: &mut Scope,
    conditional: bool,
) {
    super::scope_flow::evaluate(
        expr,
        scope,
        conditional,
        bindings::resolve_expr,
        |e, current| {
            ExprWalker {
                walker,
                scope: current,
            }
            .inspect(e);
        },
    );
}

struct ExprWalker<'a, 'b> {
    walker: &'a mut Walker<'b>,
    scope: &'a Scope,
}

impl ExprWalker<'_, '_> {
    fn inspect(&mut self, expr: &Expr) {
        match classify_expr(expr) {
            ExprKind::Comprehension => {
                if let Some((gens, key, value)) = as_comprehension(expr) {
                    let later = self.walker.last_writes.deferred(expr);
                    self.walk_comprehension(gens, key.into_iter().chain([value]), later);
                }
            }
            ExprKind::Lambda => {
                if let Expr::Lambda(lam) = expr {
                    self.walk_lambda(lam);
                }
            }
            ExprKind::Name => {
                if let Expr::Name(name) = expr {
                    if matches!(name.ctx, ExprContext::Load) {
                        match self.scope.get(name.id.as_str()) {
                            Some(Binding::PageIterator(op_idx)) => {
                                self.walker.taint_page_iter(*op_idx);
                            }
                            Some(Binding::Uncertain(u)) => {
                                for &op_idx in &u.page_iter_ops {
                                    self.walker.taint_page_iter(op_idx);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            ExprKind::Call => {
                if let Expr::Call(call) = expr {
                    self.check_call(call);
                }
            }
            ExprKind::Named | ExprKind::BoolOp | ExprKind::If | ExprKind::Container => {}
            ExprKind::Leaf => {}
        }
    }
}

impl ExprWalker<'_, '_> {
    fn walk_lambda(&mut self, lam: &ruff_python_ast::ExprLambda) {
        let mut inner = self.scope.clone();
        (self.walker.last_writes).forget_nones(&mut inner, lam.start());
        if let Some(params) = &lam.parameters {
            for default in params
                .iter_non_variadic_params()
                .filter_map(|p| p.default.as_deref())
            {
                walk_expr(self.walker, default, self.scope);
            }
            bindings::bind_params(params, &mut inner, Binding::Local);
        }
        self.walker
            .in_loop(LoopState::None, |w| walk_expr(w, &lam.body, &inner));
    }

    fn walk_comprehension<'a>(
        &mut self,
        generators: &'a [Comprehension],
        elts: impl IntoIterator<Item = &'a Expr>,
        later: Option<TextSize>,
    ) {
        let prev = self.walker.loop_state;
        let mut inner = self.scope.clone();
        for (idx, gen) in generators.iter().enumerate() {
            if idx > 0 {
                self.walker.loop_state = LoopState::For;
            }
            walk_expr(self.walker, &gen.iter, &inner);
            // Only the first source is read where a generator is written.
            if let Some(start) = later.filter(|_| idx == 0) {
                self.walker.last_writes.forget_nones(&mut inner, start);
            }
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

    fn push_unresolved(&mut self, call: &ExprCall) {
        self.walker
            .facts
            .unresolved_send_lines
            .push(syntax::line_number(
                self.walker.source,
                call.range().start().to_u32(),
            ));
    }

    fn check_call(&mut self, call: &ExprCall) {
        if self
            .walker
            .handled_paginates
            .contains_key(&call.range().start().to_u32())
        {
            return;
        }
        let Expr::Attribute(attr) = call.func.as_ref() else {
            return;
        };
        let method = attr.attr.as_str();
        if let Some(binding) = bindings::resolve_expr(&attr.value, self.scope) {
            if let Binding::Uncertain(ref u) = binding {
                if uncertain::is_uncertain_send(u, method, call) {
                    self.push_unresolved(call);
                    return;
                }
            }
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
                        super::cursor::apply(self.walker.cursor, call, &mut op);
                        self.walker.facts.operations.push(op);
                    }
                    None => self.push_unresolved(call),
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
                    self.push_unresolved(call);
                }
                return;
            }
        }
        if syntax::DYNAMO_METHODS.contains(&method) && syntax::is_dynamodb_kwarg(method, call) {
            self.push_unresolved(call);
        }
    }
}
