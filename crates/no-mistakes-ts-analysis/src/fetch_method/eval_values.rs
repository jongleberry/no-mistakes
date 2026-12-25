use super::env::ConstValue;
use super::eval::{join_init_methods, BindingLookup, InitMethod};
use no_mistakes_ts_facts::ast::{
    js_literal, member_property_name, property_key_name, template_quasi_text,
};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, NewExpression, ObjectProperty, TemplateLiteral, UnaryOperator};

pub(super) const MAX_DEPTH: usize = 8;

pub(super) enum KeyMatch {
    Method,
    Other,
    Unknown,
}

pub(super) fn eval_property_key(
    prop: &ObjectProperty<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> KeyMatch {
    if let Some(key) = property_key_name(&prop.key) {
        return if key == "method" {
            KeyMatch::Method
        } else {
            KeyMatch::Other
        };
    }
    if !prop.computed {
        return KeyMatch::Unknown;
    }
    let Some(expr) = prop.key.as_expression() else {
        return KeyMatch::Unknown;
    };
    match unwrap_ts_wrappers(expr) {
        Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_) => KeyMatch::Other,
        other => match eval_static_string(other, lookup, depth + 1) {
            Some(key) if key == "method" => KeyMatch::Method,
            Some(_) => KeyMatch::Other,
            None => KeyMatch::Unknown,
        },
    }
}

pub(super) fn eval_method_value(
    expr: &Expression<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> InitMethod {
    if depth >= MAX_DEPTH {
        return InitMethod::Unknown;
    }
    let unwrapped = unwrap_ts_wrappers(expr);
    if matches!(unwrapped, Expression::UnaryExpression(u) if u.operator == UnaryOperator::Void) {
        return InitMethod::ExplicitUndefined;
    }
    if let Expression::Identifier(id) = unwrapped {
        if id.name == "undefined" && !lookup.is_bound(id.span.start) {
            return InitMethod::ExplicitUndefined;
        }
    }
    if let Expression::ConditionalExpression(cond) = unwrapped {
        let left = eval_method_value(&cond.consequent, lookup, depth + 1);
        let right = eval_method_value(&cond.alternate, lookup, depth + 1);
        return join_init_methods(left, right);
    }
    eval_static_string(unwrapped, lookup, depth + 1)
        .and_then(|raw| normalize_method_token(&raw))
        .map_or(InitMethod::Unknown, InitMethod::Known)
}

pub(super) fn eval_static_string(
    expr: &Expression<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> Option<String> {
    if depth >= MAX_DEPTH {
        return None;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(s) => Some(js_literal(s).into_owned()),
        Expression::TemplateLiteral(t) => eval_template_string(t, lookup, depth + 1),
        Expression::Identifier(id) => match lookup.resolve_const(id.span.start) {
            Some(ConstValue::String(s)) => Some(s),
            _ => None,
        },
        Expression::ConditionalExpression(cond) => {
            let left = eval_static_string(&cond.consequent, lookup, depth + 1)?;
            let right = eval_static_string(&cond.alternate, lookup, depth + 1)?;
            (left == right).then_some(left)
        }
        _ => None,
    }
}

fn eval_template_string(
    template: &TemplateLiteral<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> Option<String> {
    let mut out = String::new();
    for (idx, quasi) in template.quasis.iter().enumerate() {
        quasi.value.cooked?;
        out.push_str(&template_quasi_text(quasi));
        if let Some(expr) = template.expressions.get(idx) {
            out.push_str(&eval_static_string(expr, lookup, depth + 1)?);
        }
    }
    Some(out)
}

fn normalize_method_token(raw: &str) -> Option<String> {
    (!raw.is_empty() && raw.bytes().all(|b| b.is_ascii_graphic()))
        .then(|| raw.to_ascii_uppercase())
}

pub(super) fn is_global_request_new(
    new_expr: &NewExpression<'_>,
    lookup: &mut dyn BindingLookup,
) -> bool {
    match unwrap_ts_wrappers(&new_expr.callee) {
        Expression::Identifier(id) => id.name == "Request" && !lookup.is_bound(id.span.start),
        other => other.as_member_expression().is_some_and(|member| {
            member_property_name(member).as_deref() == Some("Request")
                && matches!(unwrap_ts_wrappers(member.object()), Expression::Identifier(root)
                    if matches!(root.name.as_str(), "globalThis" | "window" | "self" | "global")
                        && !lookup.is_bound(root.span.start))
        }),
    }
}
