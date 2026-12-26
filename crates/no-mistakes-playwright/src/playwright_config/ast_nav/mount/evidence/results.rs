use super::{object_assign, BTreeSet, Evidence, Expression};
use oxc_ast::ast::IdentifierReference;

impl<'a> Evidence<'_, 'a> {
    pub(super) fn identifier<'v>(
        &self,
        id: &'v IdentifierReference<'a>,
        seen: &mut BTreeSet<&'v str>,
        pending: &mut Vec<&'v Expression<'a>>,
    ) -> Option<u32> {
        let name = id.name.as_str();
        if let Some(start) = self.locals.get(name) {
            return *start;
        }
        if self.written.contains(name) {
            return Some(id.span.start);
        }
        if seen.insert(name) {
            if let Some(expr) = self.bindings.get(name) {
                pending.push(expr);
            } else {
                return self.declared(name);
            }
        }
        None
    }
}

/// Only expressions that can supply the returned config belong on this stack.
pub(super) fn expand<'v, 'a>(
    expression: &'v Expression<'a>,
    pending: &mut Vec<&'v Expression<'a>>,
) {
    match expression {
        Expression::ConditionalExpression(choice) => {
            pending.extend([&choice.consequent, &choice.alternate]);
        }
        Expression::LogicalExpression(choice) => {
            pending.extend([&choice.left, &choice.right]);
        }
        Expression::AssignmentExpression(assignment) => pending.push(&assignment.right),
        Expression::SequenceExpression(sequence) => {
            pending.extend(sequence.expressions.last());
        }
        Expression::AwaitExpression(wait) => pending.push(&wait.argument),
        Expression::CallExpression(call) if object_assign(call) => {
            pending.extend(call.arguments.iter().filter_map(|arg| arg.as_expression()));
        }
        Expression::CallExpression(call) => {
            if let Some(first) = call.arguments.first() {
                pending.extend(first.as_expression());
            } else {
                pending.push(&call.callee);
            }
        }
        _ => {}
    }
}
