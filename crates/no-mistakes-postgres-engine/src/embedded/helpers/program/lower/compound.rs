//! Lowering of compound expressions (members, literals with children,
//! conditionals, operators), kept apart so `lower` stays a flat dispatch.

use super::expr::lower;
use super::Scope;
use crate::embedded::helpers::program::{Entry, Expr};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BinaryOperator, ChainElement, Expression, LogicalOperator, ObjectPropertyKind, PropertyKey,
};

pub(super) fn member_expression(scope: &mut Scope<'_, '_>, node: &Expression<'_>) -> Expr {
    match node {
        Expression::StaticMemberExpression(member) => Expr::Member(
            Box::new(lower(scope, &member.object)),
            member.property.name.to_string(),
        ),
        Expression::ComputedMemberExpression(member) => computed_member(scope, member),
        Expression::ChainExpression(chain) => match &chain.expression {
            ChainElement::StaticMemberExpression(member) => Expr::Member(
                Box::new(lower(scope, &member.object)),
                member.property.name.to_string(),
            ),
            ChainElement::ComputedMemberExpression(member) => computed_member(scope, member),
            ChainElement::CallExpression(call) => super::expr::call_expression(scope, call),
            _ => Expr::Opaque,
        },
        _ => Expr::Opaque,
    }
}

fn computed_member(
    scope: &mut Scope<'_, '_>,
    member: &oxc_ast::ast::ComputedMemberExpression<'_>,
) -> Expr {
    match unwrap_ts_wrappers(&member.expression) {
        Expression::StringLiteral(key) => Expr::Member(
            Box::new(lower(scope, &member.object)),
            no_mistakes_ts_facts::ast::js_literal(key).into_owned(),
        ),
        other => Expr::ComputedMember(
            Box::new(lower(scope, &member.object)),
            Box::new(lower(scope, other)),
        ),
    }
}

pub(super) fn array_literal(
    scope: &mut Scope<'_, '_>,
    array: &oxc_ast::ast::ArrayExpression<'_>,
) -> Expr {
    let mut elements = Vec::with_capacity(array.elements.len());
    for element in &array.elements {
        let Some(element) = element.as_expression() else {
            return Expr::Opaque;
        };
        elements.push(lower(scope, element));
    }
    Expr::Array(elements)
}

pub(super) fn conditional(
    scope: &mut Scope<'_, '_>,
    branch: &oxc_ast::ast::ConditionalExpression<'_>,
) -> Expr {
    Expr::Cond(
        Box::new(lower(scope, &branch.test)),
        Box::new(lower(scope, &branch.consequent)),
        Box::new(lower(scope, &branch.alternate)),
    )
}

pub(super) fn logical(
    scope: &mut Scope<'_, '_>,
    logical: &oxc_ast::ast::LogicalExpression<'_>,
) -> Expr {
    let left = Box::new(lower(scope, &logical.left));
    let right = Box::new(lower(scope, &logical.right));
    match logical.operator {
        LogicalOperator::And => Expr::And(left, right),
        LogicalOperator::Or => Expr::Or(left, right),
        LogicalOperator::Coalesce => Expr::Nullish(left, right),
    }
}

pub(super) fn binary_expression(
    scope: &mut Scope<'_, '_>,
    binary: &oxc_ast::ast::BinaryExpression<'_>,
) -> Expr {
    if let (BinaryOperator::In, Expression::StringLiteral(key), Expression::Identifier(object)) = (
        binary.operator,
        unwrap_ts_wrappers(&binary.left),
        unwrap_ts_wrappers(&binary.right),
    ) {
        let key = no_mistakes_ts_facts::ast::js_literal(key);
        // Neither the spread sentinel nor a prototype setter proves an own key.
        if !matches!(key.as_ref(), "..." | "__proto__")
            && scope
                .params
                .iter()
                .any(|param| param == object.name.as_str())
        {
            return Expr::HasKey(object.name.to_string(), key.into_owned());
        }
    }
    let (strict, negate) = match binary.operator {
        BinaryOperator::Instanceof
            if !scope.is_rebound("Date") && binary.right.is_specific_id("Date") =>
        {
            if let Expression::Identifier(id) = &binary.left {
                return Expr::DateInstance(id.name.to_string());
            }
            return Expr::Opaque;
        }
        BinaryOperator::StrictEquality => (true, false),
        BinaryOperator::StrictInequality => (true, true),
        BinaryOperator::Equality => (false, false),
        BinaryOperator::Inequality => (false, true),
        BinaryOperator::Addition => {
            return Expr::Add(
                Box::new(lower(scope, &binary.left)),
                Box::new(lower(scope, &binary.right)),
            );
        }
        _ => {
            return Expr::ReadOnly(vec![
                lower(scope, &binary.left),
                lower(scope, &binary.right),
            ]);
        }
    };
    Expr::Eq(
        Box::new(lower(scope, &binary.left)),
        Box::new(lower(scope, &binary.right)),
        strict,
        negate,
    )
}

/// Only a literal regexp on one bare binding can guard a continuation.
/// Calls on a user-provided matcher could execute arbitrary code.
pub(super) fn regex_guard(test: &Expression<'_>) -> Option<String> {
    let Expression::UnaryExpression(negated) = unwrap_ts_wrappers(test) else {
        return None;
    };
    if negated.operator != oxc_ast::ast::UnaryOperator::LogicalNot {
        return None;
    }
    let Expression::CallExpression(call) = unwrap_ts_wrappers(&negated.argument) else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    if call.optional
        || member.optional
        || member.property.name != "test"
        || !matches!(member.object, Expression::RegExpLiteral(_))
    {
        return None;
    }
    let [oxc_ast::ast::Argument::Identifier(id)] = call.arguments.as_slice() else {
        return None;
    };
    Some(id.name.to_string())
}

pub(super) fn object_literal(
    scope: &mut Scope<'_, '_>,
    object: &oxc_ast::ast::ObjectExpression<'_>,
) -> Expr {
    let mut entries = Vec::with_capacity(object.properties.len());
    for property in &object.properties {
        match property {
            ObjectPropertyKind::MethodProperty(_) => return Expr::Opaque,
            ObjectPropertyKind::SpreadProperty(spread) => {
                entries.push(Entry::Spread(lower(scope, &spread.argument)));
            }
            ObjectPropertyKind::ObjectProperty(property) => {
                let Some(key) = static_key(&property.key) else {
                    return Expr::Opaque;
                };
                entries.push(Entry::Prop(key, lower(scope, &property.value)));
            }
        }
    }
    Expr::Object(entries)
}

/// The property name a non-computed key, or a computed string literal, gives.
pub(super) fn static_key(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(ident) if !key.is_computed() => Some(ident.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) | PropertyKey::StringLiteral(literal) => {
            Some(no_mistakes_ts_facts::ast::js_literal(literal).into_owned())
        }
        _ => None,
    }
}
