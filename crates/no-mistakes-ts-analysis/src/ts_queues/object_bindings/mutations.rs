use super::ObjectBindings;
use oxc_ast::ast::{
    AssignmentTarget, AssignmentTargetMaybeDefault, AssignmentTargetProperty, Expression,
    MemberExpression, SimpleAssignmentTarget, UnaryOperator,
};
use oxc_ast::ast_kind::AstKind;

pub(super) fn record_node<'a>(bindings: &mut ObjectBindings<'a>, kind: AstKind<'a>) {
    match kind {
        AstKind::AssignmentExpression(assign) => {
            if let AssignmentTarget::AssignmentTargetIdentifier(id) = &assign.left {
                let clear = assign.operator == oxc_ast::ast::AssignmentOperator::Assign
                    && assign.right.get_inner_expression().is_null_or_undefined();
                bindings.record_reassignment(id.name.as_str(), id.span.start, clear);
            } else {
                record_assignment_target(bindings, &assign.left);
            }
        }
        AstKind::UpdateExpression(update) => record_simple_target(bindings, &update.argument),
        AstKind::UnaryExpression(unary) if unary.operator == UnaryOperator::Delete => {
            record_expr_root(bindings, &unary.argument);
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
    if let AssignmentTarget::ArrayAssignmentTarget(array) = target {
        for element in array
            .elements
            .iter()
            .filter_map(|e| e.as_assignment_target_maybe_default())
        {
            record_maybe_default(bindings, element);
        }
        if let Some(rest) = &array.rest {
            record_assignment_target(bindings, &rest.target);
        }
    } else if let AssignmentTarget::ObjectAssignmentTarget(object) = target {
        for property in &object.properties {
            match property {
                AssignmentTargetProperty::AssignmentTargetPropertyIdentifier(id) => {
                    bindings.record_reassignment(
                        id.binding.name.as_str(),
                        id.binding.span.start,
                        false,
                    );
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
}

fn record_maybe_default<'a>(
    bindings: &mut ObjectBindings<'a>,
    target: &AssignmentTargetMaybeDefault<'a>,
) {
    let target = match target {
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(def) => &def.binding,
        other => other.as_assignment_target().expect("assignment target"),
    };
    record_assignment_target(bindings, target);
}

fn record_simple_target<'a>(
    bindings: &mut ObjectBindings<'a>,
    target: &SimpleAssignmentTarget<'a>,
) {
    match target {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
            bindings.record_reassignment(id.name.as_str(), id.span.start, false);
        }
        other => {
            if let Some(expr) = other
                .as_member_expression()
                .map(MemberExpression::object)
                .or_else(|| other.get_expression())
            {
                record_expr_root(bindings, expr);
            }
        }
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

fn record_expr_root<'a>(bindings: &mut ObjectBindings<'a>, expr: &Expression<'a>) {
    if let Some((name, at)) = expr_root(expr) {
        bindings.record_mutated_root(name, at);
    }
}

pub(super) fn expr_root<'a>(mut expr: &Expression<'a>) -> Option<(&'a str, u32)> {
    loop {
        expr = expr.get_inner_expression();
        if let Expression::Identifier(id) = expr {
            return Some((id.name.as_str(), id.span.start));
        }
        expr = expr_member(expr)?.object();
    }
}

fn expr_member<'a, 'b>(expr: &'b Expression<'a>) -> Option<&'b MemberExpression<'a>> {
    match expr {
        Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
        other => other.as_member_expression(),
    }
}
