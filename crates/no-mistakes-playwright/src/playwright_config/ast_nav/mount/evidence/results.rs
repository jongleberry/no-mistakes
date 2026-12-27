use super::{BTreeSet, Evidence, Expression};
use oxc_ast::ast::{CallExpression, IdentifierReference};

impl<'a> Evidence<'_, 'a> {
    pub(super) fn identifier<'v>(
        &'v self,
        id: &'v IdentifierReference<'a>,
        seen: &mut BTreeSet<&'v str>,
        pending: &mut Vec<&'v Expression<'a>>,
    ) -> Option<u32> {
        // A branch of an argument can reference the caller even when the
        // factory parameter has the same name. Visit each capture once.
        if let Some((key, source)) = self.bindings.get_key_value(&format!(":{}", id.span.start)) {
            if seen.insert(key.as_str()) {
                pending.push(source);
            }
            return None;
        }
        let name = id.name.as_str();
        if let Some(start) = self.locals.get(name) {
            return *start;
        }
        if self.bindings.contains_key(&format!("?{name}")) || self.written.contains(name) {
            return Some(id.span.start);
        }
        if seen.insert(name) {
            pending.extend(self.bindings.get(&format!("={name}")).copied());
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

pub(in super::super) fn object_assign(call: &CallExpression<'_>) -> bool {
    matches!(call.callee.get_inner_expression(), Expression::StaticMemberExpression(member)
        if member.property.name == "assign" && matches!(member.object.get_inner_expression(), Expression::Identifier(id) if id.name == "Object"))
}
