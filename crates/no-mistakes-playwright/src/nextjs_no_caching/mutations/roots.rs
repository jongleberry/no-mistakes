use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ChainElement, Expression};

pub(super) fn member_root_identifier<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(expr) {
        Expression::StaticMemberExpression(m) => root_identifier(&m.object),
        Expression::ComputedMemberExpression(m) => root_identifier(&m.object),
        Expression::PrivateFieldExpression(m) => root_identifier(&m.object),
        Expression::ChainExpression(c) => match &c.expression {
            ChainElement::StaticMemberExpression(m) => root_identifier(&m.object),
            ChainElement::ComputedMemberExpression(m) => root_identifier(&m.object),
            ChainElement::PrivateFieldExpression(m) => root_identifier(&m.object),
            ChainElement::TSNonNullExpression(e) => member_root_identifier(&e.expression),
            ChainElement::CallExpression(_) => None,
        },
        _ => None,
    }
}

pub(super) fn root_identifier<'a>(mut expr: &'a Expression<'a>) -> Option<&'a str> {
    loop {
        expr = unwrap_ts_wrappers(expr);
        match expr {
            Expression::Identifier(id) => return Some(id.name.as_str()),
            Expression::StaticMemberExpression(m) => expr = &m.object,
            Expression::ComputedMemberExpression(m) => expr = &m.object,
            Expression::PrivateFieldExpression(m) => expr = &m.object,
            Expression::ChainExpression(c) => match &c.expression {
                ChainElement::StaticMemberExpression(m) => expr = &m.object,
                ChainElement::ComputedMemberExpression(m) => expr = &m.object,
                ChainElement::PrivateFieldExpression(m) => expr = &m.object,
                ChainElement::TSNonNullExpression(e) => expr = &e.expression,
                ChainElement::CallExpression(_) => return None,
            },
            _ => return None,
        }
    }
}

pub(super) fn is_non_mutating_call(callee: &Expression<'_>) -> bool {
    match callee {
        Expression::Identifier(id) => id.name == "fetch",
        Expression::StaticMemberExpression(m) => {
            m.property.name == "freeze"
                && matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id) if id.name == "Object")
        }
        _ => false,
    }
}
