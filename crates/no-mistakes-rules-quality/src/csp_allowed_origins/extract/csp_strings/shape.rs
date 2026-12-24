use super::detect::{
    call_has_csp_callee, csp_header_object_value, object_is_csp_source_map,
    unwrap_join_array_target,
};
use super::eval::{eval_static_string, static_template_text};
use super::is_static_csp_policy_string;
use super::report_only::{array_is_report_only, object_has_report_only};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrayExpression, ArrayExpressionElement, BinaryOperator, CallExpression, Expression,
    ObjectExpression, ObjectPropertyKind, TemplateLiteral,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum FragmentMode {
    PolicyShape,
    StringFragment,
    AnyDirectiveFragment,
}

pub(in super::super) fn expr_has_csp_policy_shape(expr: &Expression<'_>) -> bool {
    expr_matches(expr, FragmentMode::PolicyShape)
}

pub(super) fn expr_contains_csp_string_fragment(expr: &Expression<'_>) -> bool {
    expr_matches(expr, FragmentMode::StringFragment)
}

pub(super) fn expr_contains_any_csp_fragment(expr: &Expression<'_>) -> bool {
    expr_matches(expr, FragmentMode::AnyDirectiveFragment)
}

pub(super) fn template_contains_csp_fragment(template: &TemplateLiteral<'_>) -> bool {
    template_matches(template, FragmentMode::StringFragment)
}

pub(super) fn array_has_csp_policy_shape(array: &ArrayExpression<'_>) -> bool {
    array_matches(array, FragmentMode::PolicyShape)
}

pub(super) fn join_array_contains_csp_fragment(array: &ArrayExpression<'_>) -> bool {
    array_matches(array, FragmentMode::StringFragment)
}

fn object_contains_csp_source_map(obj: &ObjectExpression<'_>) -> bool {
    object_is_csp_source_map(obj)
        || obj.properties.iter().any(|prop| {
            let value = match prop {
                ObjectPropertyKind::ObjectProperty(prop) => &prop.value,
                ObjectPropertyKind::MethodProperty(_) => return false,
                ObjectPropertyKind::SpreadProperty(spread) => &spread.argument,
            };
            matches!(
                unwrap_ts_wrappers(value),
                Expression::ObjectExpression(inner)
                    if csp_header_object_value(inner).is_none()
                        && object_contains_csp_source_map(inner)
            )
        })
}

fn object_matches(obj: &ObjectExpression<'_>, mode: FragmentMode) -> bool {
    match mode {
        FragmentMode::PolicyShape => object_contains_csp_source_map(obj),
        FragmentMode::StringFragment => false,
        FragmentMode::AnyDirectiveFragment => {
            object_is_csp_source_map(obj)
                || obj.properties.iter().any(|prop| match prop {
                    ObjectPropertyKind::ObjectProperty(prop) => {
                        expr_matches(&prop.value, FragmentMode::AnyDirectiveFragment)
                    }
                    ObjectPropertyKind::MethodProperty(_) => false,
                    ObjectPropertyKind::SpreadProperty(spread) => {
                        expr_matches(&spread.argument, FragmentMode::AnyDirectiveFragment)
                    }
                })
        }
    }
}

fn arg_matches(arg: &Argument<'_>, mode: FragmentMode) -> bool {
    match arg {
        Argument::SpreadElement(spread) => expr_matches(&spread.argument, mode),
        other => expr_matches(other.to_expression(), mode),
    }
}

fn array_matches(array: &ArrayExpression<'_>, mode: FragmentMode) -> bool {
    array.elements.iter().any(|element| match element {
        ArrayExpressionElement::SpreadElement(spread) => expr_matches(&spread.argument, mode),
        other => other
            .as_expression()
            .is_some_and(|expr| expr_matches(expr, mode)),
    })
}

fn template_matches(template: &TemplateLiteral<'_>, mode: FragmentMode) -> bool {
    if mode == FragmentMode::PolicyShape && template.expressions.is_empty() {
        return static_template_text(template).is_some_and(|t| is_static_csp_policy_string(&t));
    }
    let inner_mode = match mode {
        FragmentMode::PolicyShape => FragmentMode::StringFragment,
        other => other,
    };
    template.quasis.iter().any(|quasi| {
        quasi.value.cooked.is_some()
            && no_mistakes_ts_facts::ast::template_quasi_text(quasi).contains("-src")
    }) || template
        .expressions
        .iter()
        .any(|expr| expr_matches(expr, inner_mode))
}

fn eval_static_join(array: &ArrayExpression<'_>, call: &CallExpression<'_>) -> Option<String> {
    if call.arguments.len() > 1 {
        return None;
    }
    let sep = match call.arguments.first() {
        None => std::borrow::Cow::Borrowed(","),
        Some(arg) => eval_static_string(arg.as_expression()?)?,
    };
    let mut parts = Vec::with_capacity(array.elements.len());
    for element in &array.elements {
        parts.push(eval_static_string(element.as_expression()?)?.into_owned());
    }
    Some(parts.join(&sep))
}

fn expr_matches(expr: &Expression<'_>, mode: FragmentMode) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(lit) => {
            let text = no_mistakes_ts_facts::ast::js_literal(lit);
            match mode {
                FragmentMode::PolicyShape => is_static_csp_policy_string(&text),
                FragmentMode::StringFragment | FragmentMode::AnyDirectiveFragment => {
                    text.contains("-src")
                }
            }
        }
        Expression::TemplateLiteral(tpl) => template_matches(tpl, mode),
        Expression::BinaryExpression(bin) if bin.operator == BinaryOperator::Addition => {
            if mode == FragmentMode::PolicyShape {
                if let Some(text) = eval_static_string(expr) {
                    return is_static_csp_policy_string(&text);
                }
            }
            let inner_mode = match mode {
                FragmentMode::PolicyShape => FragmentMode::StringFragment,
                other => other,
            };
            expr_matches(&bin.left, inner_mode) || expr_matches(&bin.right, inner_mode)
        }
        Expression::ConditionalExpression(cond) => {
            expr_matches(&cond.consequent, mode) || expr_matches(&cond.alternate, mode)
        }
        Expression::LogicalExpression(logical) => {
            expr_matches(&logical.left, mode) || expr_matches(&logical.right, mode)
        }
        Expression::ArrayExpression(array) => {
            !array_is_report_only(array) && array_matches(array, mode)
        }
        Expression::ObjectExpression(obj) => {
            csp_header_object_value(obj).is_none()
                && !object_has_report_only(obj)
                && object_matches(obj, mode)
        }
        Expression::CallExpression(call) => {
            if let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) {
                if !member.optional && member.property.name.as_str() == "join" {
                    if let Some((array, unfiltered)) = unwrap_join_array_target(&member.object) {
                        if mode == FragmentMode::PolicyShape && unfiltered {
                            if let Some(joined) = eval_static_join(array, call) {
                                return is_static_csp_policy_string(&joined);
                            }
                        }
                        if array_matches(array, FragmentMode::StringFragment) {
                            return true;
                        }
                    }
                }
            }
            let arg_mode = if call_has_csp_callee(call) {
                FragmentMode::AnyDirectiveFragment
            } else {
                mode
            };
            call.arguments.iter().any(|arg| arg_matches(arg, arg_mode))
        }
        _ => false,
    }
}
