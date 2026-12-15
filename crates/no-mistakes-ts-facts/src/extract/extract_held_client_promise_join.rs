use super::extract_held_client::HeldClientCheckout;
use super::extract_held_client_helpers::collect_awaited_calls;
use super::ImportCollector;
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    ArrowFunctionExpression, AwaitExpression, ForOfStatement, FunctionBody, Statement,
    VariableDeclaration, YieldExpression,
};
use oxc_ast_visit::{walk, Visit};

impl ImportCollector {
    pub(super) fn note_held_client_promise_joins(&mut self, statements: &[Statement<'_>]) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let mut scan = JoinScan {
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
            // A later suspension on any checkout segment that still holds this
            // client can run the saved continuation. A segment that stops at a
            // synchronous release does not cover that await, so the call stays
            // unjoined. If any segment still covers a suspension, the join is
            // not proven to happen after release and the finding stays.
            if suspension_while_held(call.0, owner, checkouts, &scan.suspensions) {
                awaited.insert(call);
            }
        }
    }
}

pub(super) fn suspension_while_held(
    call_at: u32,
    owner: Option<crate::extract::CallableId>,
    checkouts: &[HeldClientCheckout],
    suspensions: &[u32],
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
    suspensions.iter().any(|at| {
        *at > call_at
            && checkouts.iter().any(|checkout| {
                checkout.owner == owner
                    && connects.contains(&checkout.connect_call_start)
                    && checkout.hold_start <= *at
                    && *at < checkout.hold_end
            })
    })
}

struct JoinScan {
    produced: FxHashSet<(u32, u32)>,
    suspensions: Vec<u32>,
    promise_is_global: bool,
}

impl<'a> Visit<'a> for JoinScan {
    fn visit_function_body(&mut self, _: &FunctionBody<'a>) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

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

    fn visit_await_expression(&mut self, expr: &AwaitExpression<'a>) {
        self.suspensions.push(expr.span.start);
        walk::walk_await_expression(self, expr);
    }

    fn visit_yield_expression(&mut self, expr: &YieldExpression<'a>) {
        self.suspensions.push(expr.span.start);
        walk::walk_yield_expression(self, expr);
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        if stmt.r#await {
            self.suspensions.push(stmt.span.start);
        }
        walk::walk_for_of_statement(self, stmt);
    }
}
