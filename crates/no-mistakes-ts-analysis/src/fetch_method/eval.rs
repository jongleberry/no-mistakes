use super::env::ConstValue;
use super::eval_values::{
    eval_method_value, eval_property_key, is_global_request_new, KeyMatch, MAX_DEPTH,
};
use super::request_type::{is_clone_call, unwrap_input_tracking_request};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ChainElement, Expression, IdentifierReference, LogicalOperator, NewExpression,
    ObjectExpression, ObjectPropertyKind, UnaryOperator,
};

pub(super) trait BindingLookup {
    fn is_bound(&mut self, ident: &IdentifierReference<'_>) -> bool;
    fn resolve_const(&mut self, ident: &IdentifierReference<'_>) -> Option<ConstValue>;
    fn is_possible_request(&mut self, ident: &IdentifierReference<'_>) -> bool;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InitMethod {
    NoMethod,
    ExplicitUndefined,
    Known(String),
    Unknown,
}

pub(super) fn eval_fetch_args_method(
    arguments: &[Argument<'_>],
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> Option<String> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let base = match arguments.first() {
        None => Some("GET".to_string()),
        Some(Argument::SpreadElement(_)) => return None,
        Some(arg0) => base_method_from_input(arg0.as_expression()?, lookup, depth + 1),
    };
    let Some(arg1) = arguments.get(1) else {
        return base;
    };
    if matches!(arg1, Argument::SpreadElement(_)) {
        return None;
    }
    apply_options_to_base(base.as_deref(), arg1.as_expression()?, lookup, depth + 1)
}

pub(super) fn eval_request_new_method(
    new_expr: &NewExpression<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> Option<String> {
    eval_fetch_args_method(&new_expr.arguments, lookup, depth)
}

fn base_method_from_input(
    expr: &Expression<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> Option<String> {
    if depth >= MAX_DEPTH {
        return None;
    }
    let (inner, wrapped_as_request) = unwrap_input_tracking_request(expr, lookup);
    match inner {
        Expression::NewExpression(new_expr) if is_global_request_new(new_expr, lookup) => {
            eval_request_new_method(new_expr, lookup, depth + 1)
        }
        Expression::Identifier(id) => match lookup.resolve_const(id) {
            Some(ConstValue::Request { method, .. }) => method,
            _ if wrapped_as_request || lookup.is_possible_request(id) => None,
            _ => Some("GET".to_string()),
        },
        Expression::CallExpression(call) if is_clone_call(call) => None,
        Expression::ChainExpression(chain) if matches!(&chain.expression, ChainElement::CallExpression(call) if is_clone_call(call)) => {
            None
        }
        Expression::ConditionalExpression(cond) => {
            let left = base_method_from_input(&cond.consequent, lookup, depth + 1)?;
            let right = base_method_from_input(&cond.alternate, lookup, depth + 1)?;
            (left == right).then_some(left)
        }
        Expression::LogicalExpression(logical) => match logical.operator {
            LogicalOperator::And => base_method_from_input(&logical.right, lookup, depth + 1),
            LogicalOperator::Or | LogicalOperator::Coalesce => {
                let left = base_method_from_input(&logical.left, lookup, depth + 1)?;
                let right = base_method_from_input(&logical.right, lookup, depth + 1)?;
                (left == right).then_some(left)
            }
        },
        _ => (!wrapped_as_request).then(|| "GET".to_string()),
    }
}

fn apply_options_to_base(
    base: Option<&str>,
    expr: &Expression<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> Option<String> {
    if depth >= MAX_DEPTH {
        return None;
    }
    if let Expression::ConditionalExpression(cond) = unwrap_ts_wrappers(expr) {
        let left = apply_options_to_base(base, &cond.consequent, lookup, depth + 1)?;
        let right = apply_options_to_base(base, &cond.alternate, lookup, depth + 1)?;
        return (left == right).then_some(left);
    }
    match eval_init_expr(expr, lookup, depth + 1) {
        InitMethod::NoMethod | InitMethod::ExplicitUndefined => base.map(str::to_owned),
        InitMethod::Known(method) => Some(method),
        InitMethod::Unknown => None,
    }
}

pub(super) fn eval_init_expr(
    expr: &Expression<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> InitMethod {
    if depth >= MAX_DEPTH {
        return InitMethod::Unknown;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::NullLiteral(_) => InitMethod::NoMethod,
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::Void => InitMethod::NoMethod,
        Expression::Identifier(id) => {
            if id.name == "undefined" && !lookup.is_bound(id) {
                return InitMethod::NoMethod;
            }
            match lookup.resolve_const(id) {
                Some(ConstValue::Options(method)) => method,
                _ => InitMethod::Unknown,
            }
        }
        Expression::ObjectExpression(obj) => eval_object_options(obj, lookup, depth + 1),
        Expression::ConditionalExpression(cond) => {
            let left = eval_init_expr(&cond.consequent, lookup, depth + 1);
            let right = eval_init_expr(&cond.alternate, lookup, depth + 1);
            join_init_methods(left, right)
        }
        Expression::LogicalExpression(logical) => match logical.operator {
            LogicalOperator::And => {
                let right = eval_init_expr(&logical.right, lookup, depth + 1);
                join_init_methods(InitMethod::NoMethod, right)
            }
            LogicalOperator::Or | LogicalOperator::Coalesce => {
                let left = eval_init_expr(&logical.left, lookup, depth + 1);
                let right = eval_init_expr(&logical.right, lookup, depth + 1);
                join_init_methods(left, right)
            }
        },
        _ => InitMethod::Unknown,
    }
}

pub(super) fn join_init_methods(left: InitMethod, right: InitMethod) -> InitMethod {
    match (left, right) {
        (InitMethod::NoMethod, InitMethod::NoMethod) => InitMethod::NoMethod,
        (InitMethod::ExplicitUndefined, InitMethod::ExplicitUndefined) => {
            InitMethod::ExplicitUndefined
        }
        (InitMethod::Known(a), InitMethod::Known(b)) if a == b => InitMethod::Known(a),
        _ => InitMethod::Unknown,
    }
}

fn eval_object_options(
    obj: &ObjectExpression<'_>,
    lookup: &mut dyn BindingLookup,
    depth: usize,
) -> InitMethod {
    for prop in obj.properties.iter().rev() {
        match prop {
            ObjectPropertyKind::SpreadProperty(spread) => {
                match eval_init_expr(&spread.argument, lookup, depth + 1) {
                    InitMethod::NoMethod => continue,
                    other => return other,
                }
            }
            ObjectPropertyKind::ObjectProperty(p) => {
                match eval_property_key(&p.key, lookup, depth + 1) {
                    KeyMatch::Other => continue,
                    KeyMatch::Unknown => return InitMethod::Unknown,
                    KeyMatch::Method => return eval_method_value(&p.value, lookup, depth + 1),
                }
            }
            ObjectPropertyKind::MethodProperty(p) => {
                match eval_property_key(&p.key, lookup, depth + 1) {
                    KeyMatch::Other => continue,
                    KeyMatch::Unknown | KeyMatch::Method => return InitMethod::Unknown,
                }
            }
        }
    }
    InitMethod::NoMethod
}
