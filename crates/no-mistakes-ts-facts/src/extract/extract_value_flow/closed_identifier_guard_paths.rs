use oxc_ast::ast::{ChainElement, Expression};
use oxc_syntax::operator::{BinaryOperator, LogicalOperator, UnaryOperator};

pub(in super::super) fn expression(expr: &Expression<'_>) -> Option<()> {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::Identifier(_) => Some(()),
        Expression::ChainExpression(chain) => chain_expression(&chain.expression),
        Expression::StaticMemberExpression(member) => expression(&member.object),
        Expression::ComputedMemberExpression(member) => {
            super::super::super::super::write_targets::static_key(&member.expression)?;
            expression(&member.object)
        }
        _ => None,
    }
}

fn chain_expression(element: &ChainElement<'_>) -> Option<()> {
    match element {
        ChainElement::StaticMemberExpression(member) => expression(&member.object),
        ChainElement::ComputedMemberExpression(member) => {
            super::super::super::super::write_targets::static_key(&member.expression)?;
            expression(&member.object)
        }
        ChainElement::TSNonNullExpression(inner) => expression(&inner.expression),
        _ => None,
    }
}

pub(in super::super) fn coalesce_target<'a>(
    expr: &'a Expression<'a>,
) -> Option<&'a Expression<'a>> {
    let Expression::LogicalExpression(logical) = crate::syntax_helpers::unwrap_ts_wrappers(expr)
    else {
        return None;
    };
    if logical.operator != LogicalOperator::Coalesce
        || super::super::super::literal_string(&logical.right).is_none()
    {
        return None;
    }
    expression(&logical.left).map(|()| &logical.left)
}

pub(super) fn path_of(expr: &Expression<'_>) -> Option<Vec<String>> {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => Some(vec![id.name.to_string()]),
        Expression::ChainExpression(chain) => chain_path(&chain.expression),
        Expression::StaticMemberExpression(member) => {
            let mut path = path_of(&member.object)?;
            path.push(member.property.name.to_string());
            Some(path)
        }
        Expression::ComputedMemberExpression(member) => {
            let key = super::super::super::super::write_targets::static_key(&member.expression)?;
            let mut path = path_of(&member.object)?;
            path.push(key);
            Some(path)
        }
        _ => None,
    }
}

fn chain_path(element: &ChainElement<'_>) -> Option<Vec<String>> {
    match element {
        ChainElement::StaticMemberExpression(member) => {
            let mut path = path_of(&member.object)?;
            path.push(member.property.name.to_string());
            Some(path)
        }
        ChainElement::ComputedMemberExpression(member) => {
            let key = super::super::super::super::write_targets::static_key(&member.expression)?;
            let mut path = path_of(&member.object)?;
            path.push(key);
            Some(path)
        }
        ChainElement::TSNonNullExpression(inner) => path_of(&inner.expression),
        _ => None,
    }
}

pub(super) fn presence_path(expr: &Expression<'_>) -> Option<Vec<String>> {
    let expr = crate::syntax_helpers::unwrap_ts_wrappers(expr);
    if let Some(path) = path_of(expr) {
        return Some(path);
    }
    let Expression::BinaryExpression(binary) = expr else {
        return None;
    };
    if !matches!(
        binary.operator,
        BinaryOperator::StrictInequality | BinaryOperator::Inequality
    ) {
        return None;
    }
    if is_nullish(&binary.right) {
        path_of(&binary.left)
    } else if is_nullish(&binary.left) {
        path_of(&binary.right)
    } else {
        None
    }
}

fn is_nullish(expr: &Expression<'_>) -> bool {
    match crate::syntax_helpers::unwrap_ts_wrappers(expr) {
        Expression::NullLiteral(_) => true,
        Expression::Identifier(id) => id.name == "undefined",
        Expression::UnaryExpression(unary) => unary.operator == UnaryOperator::Void,
        _ => false,
    }
}
