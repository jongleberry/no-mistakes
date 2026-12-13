use super::ObjectBindings;
use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty, Expression,
    SimpleAssignmentTarget, UnaryOperator,
};
use oxc_ast::ast_kind::AstKind;

pub(super) fn record_node<'a>(bindings: &mut ObjectBindings<'a>, kind: AstKind<'a>) {
    match kind {
        AstKind::AssignmentExpression(assign) => record_assignment_target(bindings, &assign.left),
        AstKind::UpdateExpression(update) => record_simple_target(bindings, &update.argument),
        AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
            if let Some(member) = unary.argument.get_inner_expression().as_member_expression() {
                record_expr_root(bindings, member.object());
            }
        }
        AstKind::CallExpression(call) => record_mutating_call(bindings, call),
        _ => {}
    }
}

fn record_assignment_target<'a>(bindings: &mut ObjectBindings<'a>, target: &AssignmentTarget<'a>) {
    if let Some(simple) = target.as_simple_assignment_target() {
        record_simple_target(bindings, simple);
        return;
    }
    match target {
        AssignmentTarget::ArrayAssignmentTarget(array) => {
            for element in array.elements.iter().flatten() {
                record_maybe_default(bindings, element);
            }
            if let Some(rest) = &array.rest {
                record_assignment_target(bindings, &rest.target);
            }
        }
        AssignmentTarget::ObjectAssignmentTarget(object) => {
            for property in &object.properties {
                match property {
                    AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(id) => {
                        bindings
                            .record_mutated_root(id.binding.name.as_str(), id.binding.span.start);
                    }
                    AssignmentTargetProperty::AssignmentTargetPropertyProperty(prop) => {
                        record_maybe_default(bindings, &prop.binding);
                    }
                }
            }
            if let Some(rest) = &object.rest {
                record_assignment_target(bindings, &rest.target);
            }
        }
        _ => {}
    }
}

fn record_maybe_default<'a>(
    bindings: &mut ObjectBindings<'a>,
    target: &AssignmentTargetMaybeDefault<'a>,
) {
    let inner = match target {
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(def) => Some(&def.binding),
        other => other.as_assignment_target(),
    };
    if let Some(target) = inner {
        record_assignment_target(bindings, target);
    }
}

fn record_simple_target<'a>(
    bindings: &mut ObjectBindings<'a>,
    target: &SimpleAssignmentTarget<'a>,
) {
    if let SimpleAssignmentTarget::AssignmentTargetIdentifier(id) = target {
        bindings.record_mutated_root(id.name.as_str(), id.span.start);
        return;
    }
    if let Some(member) = target.as_member_expression() {
        record_expr_root(bindings, member.object());
        return;
    }
    if let Some(expr) = target.get_expression() {
        record_expr_root(bindings, expr);
    }
}

fn record_mutating_call<'a>(
    bindings: &mut ObjectBindings<'a>,
    call: &oxc_ast::ast::CallExpression<'a>,
) {
    let Some(member) = expr_member(call.callee.get_inner_expression()) else {
        return;
    };
    let Some(method) = member.static_property_name().and_then(|s| s.as_str()) else {
        return;
    };
    if let Expression::Identifier(id) = member.object().get_inner_expression() {
        if matches!(
            (id.name.as_str(), method),
            ("Object", "assign" | "defineProperty" | "defineProperties")
                | ("Reflect", "set" | "deleteProperty")
        ) {
            if let Some(target) = call.arguments.first().and_then(|arg| arg.as_expression()) {
                record_expr_root(bindings, target);
            }
            return;
        }
    }
    if matches!(
        method,
        "push"
            | "pop"
            | "shift"
            | "unshift"
            | "splice"
            | "sort"
            | "reverse"
            | "fill"
            | "copyWithin"
    ) {
        record_expr_root(bindings, member.object());
    }
}

fn record_expr_root<'a>(bindings: &mut ObjectBindings<'a>, mut expr: &Expression<'a>) {
    loop {
        expr = expr.get_inner_expression();
        if let Expression::Identifier(id) = expr {
            bindings.record_mutated_root(id.name.as_str(), id.span.start);
            return;
        }
        let Some(member) = expr_member(expr) else {
            return;
        };
        expr = member.object();
    }
}

fn expr_member<'a, 'b>(expr: &'b Expression<'a>) -> Option<&'b oxc_ast::ast::MemberExpression<'a>> {
    match expr {
        Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
        other => other.as_member_expression(),
    }
}
