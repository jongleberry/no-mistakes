use no_mistakes_ts_facts::ast::{member_property_name, property_key_name};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, CallExpression, Expression, ObjectExpression, ObjectPropertyKind, Program,
    PropertyKey, UnaryOperator,
};
use oxc_ast_visit::{walk, Visit};

/// Return `true` when `program` contains a `fetch()` call whose input or
/// options require lexical scope or `new Request()` resolution.
pub(super) fn program_needs_fetch_scope(program: &Program<'_>) -> bool {
    let mut scan = FetchScopePreflight { needed: false };
    scan.visit_program(program);
    scan.needed
}

struct FetchScopePreflight {
    needed: bool,
}

impl<'a> Visit<'a> for FetchScopePreflight {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if self.needed {
            return;
        }
        if is_fetch_callee(&call.callee) && call_needs_scope(&call.arguments) {
            self.needed = true;
            return;
        }
        walk::walk_call_expression(self, call);
    }
}

fn is_fetch_callee(callee: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(callee) {
        Expression::Identifier(id) => id.name == "fetch",
        other => other
            .as_member_expression()
            .and_then(member_property_name)
            .is_some_and(|name| name == "fetch"),
    }
}

fn call_needs_scope(args: &[Argument<'_>]) -> bool {
    if let Some(arg0) = args.first() {
        let Some(expr) = arg0.as_expression() else {
            return true;
        };
        if !is_plain_url_literal(expr) {
            return true;
        }
    }
    if let Some(arg1) = args.get(1) {
        return init_needs_scope(arg1);
    }
    false
}

fn is_plain_url_literal(mut expr: &Expression<'_>) -> bool {
    while let Expression::ParenthesizedExpression(p) = expr {
        expr = &p.expression;
    }
    matches!(
        expr,
        Expression::StringLiteral(_) | Expression::TemplateLiteral(_)
    )
}

fn init_needs_scope(arg: &Argument<'_>) -> bool {
    let Some(expr) = arg.as_expression() else {
        return true;
    };
    match unwrap_ts_wrappers(expr) {
        Expression::NullLiteral(_) => false,
        Expression::UnaryExpression(u) if u.operator == UnaryOperator::Void => false,
        Expression::ObjectExpression(obj) => object_needs_scope(obj),
        Expression::Identifier(_)
        | Expression::ConditionalExpression(_)
        | Expression::LogicalExpression(_) => true,
        _ => false,
    }
}

fn object_needs_scope(obj: &ObjectExpression<'_>) -> bool {
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            return true;
        };
        let Some(is_method) = static_key_is_method(&p.key) else {
            return true;
        };
        if is_method && !is_static_method_literal(&p.value) {
            return true;
        }
    }
    false
}

fn static_key_is_method(key: &PropertyKey<'_>) -> Option<bool> {
    if let Some(name) = property_key_name(key) {
        return Some(name == "method");
    }
    let expr = key.is_computed().then(|| key.as_expression()).flatten()?;
    match unwrap_ts_wrappers(expr) {
        Expression::NumericLiteral(_)
        | Expression::BooleanLiteral(_)
        | Expression::NullLiteral(_)
        | Expression::BigIntLiteral(_) => Some(false),
        _ => None,
    }
}

fn is_static_method_literal(expr: &Expression<'_>) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(_) => true,
        Expression::TemplateLiteral(t) => t.expressions.is_empty(),
        _ => false,
    }
}
