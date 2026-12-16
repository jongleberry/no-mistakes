use super::extract_held_client::HeldClientCheckout;
use super::extract_held_client_helpers::collect_awaited_calls;
use super::ImportCollector;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    ArrowFunctionExpression, AwaitExpression, Expression, ForOfStatement, FunctionBody,
    IfStatement, ReturnStatement, Statement, VariableDeclaration, YieldExpression,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::{GetSpan, Span};

impl ImportCollector {
    pub(super) fn note_held_client_await(&mut self, await_expr: &AwaitExpression<'_>) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let promise_is_global = self.callee_binding_scope("Promise").is_none();
        collect_awaited_calls(
            &await_expr.argument,
            promise_is_global,
            &mut self.value_flow.held_client.awaited_calls,
        );
    }

    pub(super) fn note_held_client_promise_joins(&mut self, statements: &[Statement<'_>]) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let mut scan = JoinScan {
            branches: Vec::new(),
            loops: Vec::new(),
            produced: FxHashSet::default(),
            suspensions: Vec::new(),
            promise_is_global: self.callee_binding_scope("Promise").is_none(),
        };
        for statement in statements {
            scan.visit_statement(statement);
        }
        let owner = self.current_function_id();
        let checkouts = &self.value_flow.held_client.checkouts;
        let awaited = &mut self.value_flow.held_client.awaited_calls;
        for call in scan.produced {
            // Only discard a suspension when the AST proves the two sites
            // are in opposite arms. A join on even one possible path counts.
            let possible = scan.suspensions.iter().copied().filter(|&at| {
                (at > call.0
                    || scan
                        .loops
                        .iter()
                        .any(|span| span.start <= at && call.0 < span.end))
                    && !scan.branches.iter().any(|(yes, no)| {
                        (yes.start..yes.end).contains(&call.0) && (no.start..no.end).contains(&at)
                    })
            });
            // The transaction helper is resolved later. Its hold spans the
            // callback even if an unrelated local checkout ends earlier.
            if possible.clone().next().is_some() {
                self.value_flow.held_client.callback_joins.insert(call);
            }
            if suspension_while_held(call.0, owner, checkouts, possible, |at, connect| {
                scan.loops.iter().any(|span| {
                    span.start <= at
                        && call.0 < span.end
                        && self.held_client_back_edges.contains(&(span.end, connect))
                })
            }) {
                awaited.insert(call);
            }
        }
    }
}

pub(super) fn suspension_while_held(
    call_at: u32,
    owner: Option<crate::extract::CallableId>,
    checkouts: &[HeldClientCheckout],
    mut suspensions: impl Iterator<Item = u32>,
    carried: impl Fn(u32, u32) -> bool,
) -> bool {
    let mut connects = Vec::new();
    for checkout in checkouts {
        if checkout.owner == owner
            && checkout.hold_start <= call_at
            && call_at < checkout.hold_end
            && !connects.contains(&checkout.connect_call_start)
        {
            connects.push(checkout.connect_call_start);
        }
    }
    if connects.is_empty() {
        return false;
    }
    suspensions.any(|at| {
        checkouts.iter().any(|checkout| {
            checkout.owner == owner
                && connects.contains(&checkout.connect_call_start)
                && checkout.hold_start <= at
                && at < checkout.hold_end
                && (at > call_at || carried(at, checkout.connect_call_start))
        })
    })
}

struct JoinScan {
    branches: Vec<(Span, Span)>,
    loops: Vec<Span>,
    produced: FxHashSet<(u32, u32)>,
    suspensions: Vec<u32>,
    promise_is_global: bool,
}

impl<'a> Visit<'a> for JoinScan {
    fn visit_function_body(&mut self, _: &FunctionBody<'a>) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_statement(&mut self, stmt: &Statement<'a>) {
        if stmt.is_iteration_statement() {
            // The initializer or iterable runs only once. A for-await
            // iterator, however, suspends again on each request for a value.
            let mut repeated = stmt.span();
            match stmt {
                Statement::ForOfStatement(stmt) => repeated.start = stmt.right.span().end,
                Statement::ForInStatement(stmt) => repeated.start = stmt.right.span().end,
                Statement::ForStatement(stmt) => {
                    if let Some(init) = &stmt.init {
                        repeated.start = init.span().end;
                    }
                }
                _ => {}
            }
            self.loops.push(repeated);
        }
        walk::walk_statement(self, stmt);
    }

    fn visit_if_statement(&mut self, stmt: &IfStatement<'a>) {
        // Different iterations may take different arms before release.
        if let Some(other) = stmt.alternate.as_ref().filter(|_| {
            !self
                .loops
                .iter()
                .any(|span| span.contains_inclusive(stmt.span))
        }) {
            self.branches.push((stmt.consequent.span(), other.span()));
        }
        walk::walk_if_statement(self, stmt);
    }

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.kind.is_const() {
            for item in &decl.declarations {
                if let Some(init) = &item.init {
                    collect_awaited_calls(init, self.promise_is_global, &mut self.produced);
                }
            }
        }
        walk::walk_variable_declaration(self, decl);
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        // An async return adopts the saved promise or its chained result
        // even when the caller never writes an explicit await.
        if let Some(value) = &stmt.argument {
            let adopts = match value.get_inner_expression() {
                Expression::Identifier(_) => true,
                Expression::CallExpression(call) => {
                    call.callee.as_member_expression().is_some_and(|member| {
                        matches!(
                            member.static_property_name().and_then(|name| name.as_str()),
                            Some("then" | "catch" | "finally")
                        )
                    })
                }
                _ => false,
            };
            if adopts {
                self.suspensions.push(value.span().end - 1);
            }
        }
        walk::walk_return_statement(self, stmt);
    }

    fn visit_await_expression(&mut self, expr: &AwaitExpression<'a>) {
        self.suspensions.push(expr.span.end - 1);
        walk::walk_await_expression(self, expr);
    }

    fn visit_yield_expression(&mut self, expr: &YieldExpression<'a>) {
        self.suspensions.push(expr.span.end - 1);
        walk::walk_yield_expression(self, expr);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        if stmt.r#await {
            self.suspensions.push(stmt.right.span().end);
        }
        walk::walk_for_of_statement(self, stmt);
    }
}
