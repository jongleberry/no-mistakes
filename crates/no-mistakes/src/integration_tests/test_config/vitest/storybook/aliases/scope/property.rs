use super::super::MAX_DEPTH;
use super::{Resolved, Scope};
use oxc_ast::ast::{Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind};

enum PropLookup<'a, 'b, 'c> {
    Missing,
    Found(&'a Expression<'a>, Scope<'a, 'b, 'c>),
    Opaque,
}

impl<'a, 'b, 'c> Scope<'a, 'b, 'c> {
    pub(in super::super) fn property(
        &self,
        object: &'a ObjectExpression<'a>,
        key: &str,
    ) -> Option<(&'a Expression<'a>, Scope<'a, 'b, 'c>)> {
        match lookup_property(object, key, self, 0) {
            PropLookup::Found(value, scope) => Some((value, scope)),
            PropLookup::Missing | PropLookup::Opaque => None,
        }
    }
}

fn lookup_property<'a, 'b, 'c>(
    object: &'a ObjectExpression<'a>,
    key: &str,
    scope: &Scope<'a, 'b, 'c>,
    depth: usize,
) -> PropLookup<'a, 'b, 'c> {
    if depth >= MAX_DEPTH {
        return PropLookup::Opaque;
    }
    let mut found = PropLookup::Missing;
    for prop in &object.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(prop) => {
                let name = no_mistakes_ts_facts::ast::property_key_name(&prop.key);
                if prop.key.is_computed() && name.is_none() {
                    found = PropLookup::Opaque;
                } else if name.as_deref() == Some(key) {
                    found = PropLookup::Found(&prop.value, scope.clone());
                }
            }
            ObjectPropertyKind::MethodProperty(method) => {
                let name = no_mistakes_ts_facts::ast::property_key_name(&method.key);
                if (method.key.is_computed() && name.is_none()) || name.as_deref() == Some(key) {
                    found = PropLookup::Opaque;
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                match spread_property(&spread.argument, key, scope, depth + 1) {
                    PropLookup::Missing => {}
                    next => found = next,
                }
            }
        }
    }
    found
}

// A conditional spread only preserves an earlier property if every possible
// object omits it. Follow captured constants in the scope that defined them.
fn spread_property<'a, 'b, 'c>(
    expr: &'a Expression<'a>,
    key: &str,
    scope: &Scope<'a, 'b, 'c>,
    depth: usize,
) -> PropLookup<'a, 'b, 'c> {
    if depth >= MAX_DEPTH {
        return PropLookup::Opaque;
    }
    let Resolved::Expr(value, owner) = scope.resolve_expr_in_scope(expr) else {
        return PropLookup::Opaque;
    };
    let nested = |value| spread_property(value, key, &owner, depth + 1);
    let missing = |value| matches!(nested(value), PropLookup::Missing);
    match value {
        Expression::ObjectExpression(object) => lookup_property(object, key, &owner, depth),
        Expression::ConditionalExpression(choice)
            if missing(&choice.consequent) && missing(&choice.alternate) =>
        {
            PropLookup::Missing
        }
        Expression::LogicalExpression(logical)
            if logical.operator == LogicalOperator::And && missing(&logical.right) =>
        {
            PropLookup::Missing
        }
        Expression::NullLiteral(_) => PropLookup::Missing,
        Expression::BooleanLiteral(value) if !value.value => PropLookup::Missing,
        Expression::Identifier(id)
            if id.name == "undefined"
                && !owner.is_local("undefined")
                && !owner.ctx.reassigned.contains("undefined")
                && !owner.ctx.imports.contains_key("undefined")
                && !owner.ctx.functions.contains_key("undefined") =>
        {
            PropLookup::Missing
        }
        // Preserve the config reader's convention for object wrappers.
        Expression::CallExpression(call) => {
            match call.arguments.first().and_then(|arg| arg.as_expression()) {
                Some(arg) => nested(arg),
                None => PropLookup::Opaque,
            }
        }
        _ => PropLookup::Opaque,
    }
}
