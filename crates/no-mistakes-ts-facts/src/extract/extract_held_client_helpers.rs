use crate::fx::FxHashSet;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AwaitExpression, CallExpression, ChainElement, ChainExpression, Expression, Statement,
};
use oxc_ast_visit::Visit;

pub(super) fn awaited_connect_span(
    init: &Expression<'_>,
    methods: &[String],
) -> Option<(u32, u32)> {
    let Expression::AwaitExpression(await_expr) = unwrap_ts_wrappers(init) else {
        return None;
    };
    let Expression::CallExpression(call) = unwrap_ts_wrappers(&await_expr.argument) else {
        return None;
    };
    if call.optional {
        return None;
    }
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    // The shared pass collects the union. Each rule checks its own methods on proven pools.
    if member.optional
        || (member.property.name != "connect"
            && !methods.iter().any(|m| m == member.property.name.as_str()))
    {
        return None;
    }
    Some((call.span.start, call.span.end))
}

pub(super) fn collect_awaited_calls(
    expr: &Expression<'_>,
    promise_is_global: bool,
    out: &mut FxHashSet<(u32, u32)>,
) {
    match unwrap_ts_wrappers(expr) {
        Expression::CallExpression(call) => {
            out.insert((call.span.start, call.span.end));
            if promise_is_global {
                collect_promise_combinator_calls(call, out);
            }
        }
        Expression::SequenceExpression(seq) => {
            if let Some(last) = seq.expressions.last() {
                collect_awaited_calls(last, promise_is_global, out);
            }
        }
        Expression::ConditionalExpression(cond) => {
            collect_awaited_calls(&cond.consequent, promise_is_global, out);
            collect_awaited_calls(&cond.alternate, promise_is_global, out);
        }
        Expression::LogicalExpression(logic) => {
            collect_awaited_calls(&logic.left, promise_is_global, out);
            collect_awaited_calls(&logic.right, promise_is_global, out);
        }
        Expression::AssignmentExpression(assign) => {
            collect_awaited_calls(&assign.right, promise_is_global, out);
        }
        _ => {}
    }
}

pub(super) fn promise_combinator(call: &CallExpression<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return false;
    };
    matches!(
        member.property.name.as_str(),
        "all" | "allSettled" | "any" | "race"
    ) && matches!(unwrap_ts_wrappers(&member.object), Expression::Identifier(id) if id.name == "Promise")
}

fn collect_promise_combinator_calls(call: &CallExpression<'_>, out: &mut FxHashSet<(u32, u32)>) {
    if !promise_combinator(call) {
        return;
    }
    let Some(first_arg) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
        return;
    };
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(first_arg) else {
        return;
    };
    for element in &array.elements {
        if let Some(el_expr) = element.as_expression() {
            collect_awaited_calls(el_expr, true, out);
        }
    }
}

// A top-level await suspends the callback after evaluating its operand.
pub(super) fn suspension_end(stmt: &Statement<'_>) -> Option<(u32, u32)> {
    let awaited = |expr: &Expression<'_>| match unwrap_ts_wrappers(expr) {
        Expression::AwaitExpression(wait) => {
            let mut first = FirstAwait {
                direct: wait.span.end,
                guaranteed: wait.span.end,
            };
            first.visit_expression(&wait.argument);
            Some((first.direct, first.guaranteed))
        }
        _ => None,
    };
    match stmt {
        Statement::ExpressionStatement(expr) => awaited(&expr.expression),
        Statement::VariableDeclaration(decl) => decl
            .declarations
            .iter()
            .filter_map(|item| item.init.as_ref())
            .find_map(awaited),
        _ => None,
    }
}

// Nested operands finish before their enclosing await. Function bodies
// execute on invocation, so their awaits belong to a different callback.
#[derive(Clone, Copy)]
struct FirstAwait {
    direct: u32,
    guaranteed: u32,
}

impl<'a> Visit<'a> for FirstAwait {
    // Only operands evaluated on every path establish a suspension.
    fn visit_logical_expression(&mut self, expr: &oxc_ast::ast::LogicalExpression<'a>) {
        self.visit_expression(&expr.left);
    }

    fn visit_assignment_expression(&mut self, expr: &oxc_ast::ast::AssignmentExpression<'a>) {
        // Destructuring evaluates its RHS first. An await in a target key
        // cannot bound RHS calls by source offset, and defaults can be skipped.
        if expr.left.is_simple_assignment_target() {
            self.visit_assignment_target(&expr.left);
        }
        if !expr.operator.is_logical() {
            self.visit_expression(&expr.right);
        }
    }

    fn visit_conditional_expression(&mut self, expr: &oxc_ast::ast::ConditionalExpression<'a>) {
        self.visit_expression(&expr.test);
        // Start both paths at the same cutoff. The later cutoff keeps calls
        // before either arm's await visible, including those in the second arm.
        let mut consequent = *self;
        let direct = self.direct;
        consequent.visit_expression(&expr.consequent);
        self.visit_expression(&expr.alternate);
        self.guaranteed = self.guaranteed.max(consequent.guaranteed);
        self.direct = direct;
    }

    fn visit_chain_expression(&mut self, chain: &ChainExpression<'a>) {
        let receiver = match &chain.expression {
            ChainElement::CallExpression(call) => &call.callee,
            ChainElement::TSNonNullExpression(assertion) => &assertion.expression,
            member => member.to_member_expression().object(),
        };
        let direct = self.direct;
        self.visit_expression(required_receiver(receiver));
        self.direct = direct;
    }

    fn visit_await_expression(&mut self, wait: &AwaitExpression<'a>) {
        self.direct = self.direct.min(wait.span.end);
        self.guaranteed = self.guaranteed.min(wait.span.end);
        self.visit_expression(&wait.argument);
    }

    fn visit_arrow_function_expression(&mut self, _: &oxc_ast::ast::ArrowFunctionExpression<'a>) {}

    fn visit_function_body(&mut self, _: &oxc_ast::ast::FunctionBody<'a>) {}
}

// Only the receiver of the first ?. is mandatory. Later calls and computed
// keys can all be skipped, even when they have no optional marker themselves.
fn required_receiver<'b, 'a>(mut expr: &'b Expression<'a>) -> &'b Expression<'a> {
    let mut required = expr;
    loop {
        let (inner, optional) = match expr {
            Expression::CallExpression(call) => (&call.callee, call.optional),
            Expression::TSNonNullExpression(assertion) => (&assertion.expression, false),
            _ => {
                let Some(member) = expr.as_member_expression() else {
                    return required;
                };
                (member.object(), member.optional())
            }
        };
        if optional {
            required = inner;
        }
        expr = inner;
    }
}
