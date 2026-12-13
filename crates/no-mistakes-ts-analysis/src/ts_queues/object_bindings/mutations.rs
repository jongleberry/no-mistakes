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
            if let Some(object) = member_object(unary.argument.get_inner_expression()) {
                record_expr_root(bindings, object);
            }
        }
        AstKind::CallExpression(call) => record_mutating_call(bindings, call),
        _ => {}
    }
}

fn record_assignment_target<'a>(bindings: &mut ObjectBindings<'a>, target: &AssignmentTarget<'a>) {
    match target {
        AssignmentTarget::AssignmentTargetIdentifier(id) => {
            bindings.record_mutated_root(id.name.as_str(), id.span.start);
        }
        AssignmentTarget::StaticMemberExpression(m) => record_expr_root(bindings, &m.object),
        AssignmentTarget::ComputedMemberExpression(m) => record_expr_root(bindings, &m.object),
        AssignmentTarget::PrivateFieldExpression(m) => record_expr_root(bindings, &m.object),
        AssignmentTarget::TSAsExpression(e) => record_expr_root(bindings, &e.expression),
        AssignmentTarget::TSSatisfiesExpression(e) => record_expr_root(bindings, &e.expression),
        AssignmentTarget::TSNonNullExpression(e) => record_expr_root(bindings, &e.expression),
        AssignmentTarget::TSTypeAssertion(e) => record_expr_root(bindings, &e.expression),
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
    }
}

fn record_maybe_default<'a>(
    bindings: &mut ObjectBindings<'a>,
    target: &AssignmentTargetMaybeDefault<'a>,
) {
    match target {
        AssignmentTargetMaybeDefault::AssignmentTargetWithDefault(def) => {
            record_assignment_target(bindings, &def.binding);
        }
        other => {
            if let Some(target) = other.as_assignment_target() {
                record_assignment_target(bindings, target);
            }
        }
    }
}

fn record_simple_target<'a>(
    bindings: &mut ObjectBindings<'a>,
    target: &SimpleAssignmentTarget<'a>,
) {
    match target {
        SimpleAssignmentTarget::AssignmentTargetIdentifier(id) => {
            bindings.record_mutated_root(id.name.as_str(), id.span.start);
        }
        SimpleAssignmentTarget::StaticMemberExpression(m) => record_expr_root(bindings, &m.object),
        SimpleAssignmentTarget::ComputedMemberExpression(m) => {
            record_expr_root(bindings, &m.object)
        }
        SimpleAssignmentTarget::PrivateFieldExpression(m) => record_expr_root(bindings, &m.object),
        SimpleAssignmentTarget::TSAsExpression(e) => record_expr_root(bindings, &e.expression),
        SimpleAssignmentTarget::TSSatisfiesExpression(e) => {
            record_expr_root(bindings, &e.expression)
        }
        SimpleAssignmentTarget::TSNonNullExpression(e) => record_expr_root(bindings, &e.expression),
        SimpleAssignmentTarget::TSTypeAssertion(e) => record_expr_root(bindings, &e.expression),
    }
}

fn record_mutating_call<'a>(
    bindings: &mut ObjectBindings<'a>,
    call: &oxc_ast::ast::CallExpression<'a>,
) {
    let callee = match call.callee.get_inner_expression() {
        Expression::ChainExpression(chain) => chain.expression.as_member_expression(),
        expr => expr.as_member_expression(),
    };
    let Some(member) = callee else {
        return;
    };
    let Some(method) = member.static_property_name().and_then(|s| s.as_str()) else {
        return;
    };
    if let Expression::Identifier(id) = member.object().get_inner_expression() {
        let mutates_first_arg = matches!(
            (id.name.as_str(), method),
            ("Object", "assign" | "defineProperty" | "defineProperties")
                | ("Reflect", "set" | "deleteProperty")
        );
        if mutates_first_arg {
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
        match expr {
            Expression::Identifier(id) => {
                bindings.record_mutated_root(id.name.as_str(), id.span.start);
                return;
            }
            Expression::ChainExpression(chain) => {
                if let Some(member) = chain.expression.as_member_expression() {
                    expr = member.object();
                } else {
                    return;
                }
            }
            other => {
                let Some(object) = member_object(other) else {
                    return;
                };
                expr = object;
            }
        }
    }
}

fn member_object<'a, 'b>(expr: &'b Expression<'a>) -> Option<&'b Expression<'a>> {
    match expr {
        Expression::StaticMemberExpression(m) => Some(&m.object),
        Expression::ComputedMemberExpression(m) => Some(&m.object),
        Expression::PrivateFieldExpression(m) => Some(&m.object),
        _ => None,
    }
}
