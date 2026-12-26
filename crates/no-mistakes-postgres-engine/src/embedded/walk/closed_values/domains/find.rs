mod alias;
pub(super) mod choice;
mod local;
use super::{
    unwrap_ts_wrappers, BinaryOperator, BindingPattern, CallExpression, Expression, Statement,
    UnaryOperator,
};
use oxc_span::GetSpan;
use std::ops::Range;
type FindShape<'a> = ((u32, u32), &'a str, &'a str, Option<Vec<String>>);
fn subject<'a>(
    expr: &'a Expression<'a>,
) -> Option<(&'a oxc_ast::ast::IdentifierReference<'a>, &'a str)> {
    match unwrap_ts_wrappers(expr) {
        Expression::StaticMemberExpression(field) => {
            let Expression::Identifier(obj) = unwrap_ts_wrappers(&field.object) else {
                return None;
            };
            Some((obj, field.property.name.as_str()))
        }
        Expression::Identifier(obj) => Some((obj, "")),
        _ => None,
    }
}

fn member_root<'a>(expr: &'a Expression<'a>) -> Option<&'a oxc_ast::ast::IdentifierReference<'a>> {
    let mut current = match unwrap_ts_wrappers(expr) {
        Expression::StaticMemberExpression(m) => unwrap_ts_wrappers(&m.object),
        Expression::ChainExpression(c) => {
            let oxc_ast::ast::ChainElement::StaticMemberExpression(m) = &c.expression else {
                return None;
            };
            unwrap_ts_wrappers(&m.object)
        }
        _ => return None,
    };
    loop {
        match current {
            Expression::Identifier(id) => return Some(id),
            Expression::StaticMemberExpression(m) => current = unwrap_ts_wrappers(&m.object),
            Expression::ChainExpression(c) => {
                let oxc_ast::ast::ChainElement::StaticMemberExpression(m) = &c.expression else {
                    return None;
                };
                current = unwrap_ts_wrappers(&m.object);
            }
            _ => return None,
        }
    }
}

fn rhs_keys(
    expr: &Expression<'_>,
    param: &str,
    resolve: impl FnOnce(&str) -> Option<String>,
    choose: impl FnOnce(&oxc_ast::ast::ConditionalExpression<'_>, [String; 2]) -> Option<Vec<String>>,
) -> Option<Option<Vec<String>>> {
    match unwrap_ts_wrappers(expr) {
        Expression::ConditionalExpression(c) if choice::selector(c)? != param => Some(Some(
            choose(c, [literal(&c.consequent)?, literal(&c.alternate)?])?,
        )),
        key @ Expression::StringLiteral(_) => Some(Some(vec![literal(key)?])),
        Expression::Identifier(key) if key.name != param => {
            Some(resolve(key.name.as_str()).map(|s| vec![s]))
        }
        other if member_root(other).is_some_and(|root| root.name != param) => Some(None),
        _ => None,
    }
}

pub(super) fn shape<'a>(
    c: &'a CallExpression<'_>,
    resolve: impl FnOnce(&str) -> Option<String>,
    choose: impl FnOnce(&oxc_ast::ast::ConditionalExpression<'_>, [String; 2]) -> Option<Vec<String>>,
) -> Option<FindShape<'a>> {
    let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&c.callee) else {
        return None;
    };
    if m.optional || c.optional || m.property.name != "find" {
        return None;
    }
    let [arg] = c.arguments.as_slice() else {
        return None;
    };
    let Expression::ArrowFunctionExpression(f) = arg.as_expression()? else {
        return None;
    };
    let [param] = f.params.items.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &param.pattern else {
        return None;
    };
    let Expression::BinaryExpression(b) = unwrap_ts_wrappers(f.body.as_expression()?) else {
        return None;
    };
    if f.r#async || b.operator != BinaryOperator::StrictEquality {
        return None;
    }
    let ((obj, field), key_expr) = match subject(&b.left) {
        Some((obj, field)) if obj.name == id.name => ((obj, field), &b.right),
        _ => {
            let (obj, field) = subject(&b.right)?;
            if obj.name != id.name {
                return None;
            }
            ((obj, field), &b.left)
        }
    };
    let Expression::Identifier(xs) = unwrap_ts_wrappers(&m.object) else {
        return None;
    };
    Some((
        (xs.span.start, obj.span.start),
        xs.name.as_str(),
        field,
        rhs_keys(key_expr, id.name.as_str(), resolve, choose)?,
    ))
}

/// `const x = ..` followed by `if (!x) <exit>` or `if (x) ..`, as the binding,
/// the checked reference and the range in which `x` is proven present.
pub(super) fn guard(
    first: &Statement<'_>,
    second: &Statement<'_>,
) -> Option<(u32, u32, Range<u32>)> {
    let Statement::VariableDeclaration(decl) = first else {
        return None;
    };
    let [item] = decl.declarations.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &item.id else {
        return None;
    };
    let Statement::IfStatement(test) = second else {
        return None;
    };
    if let Expression::Identifier(check) = unwrap_ts_wrappers(&test.test) {
        let body = test.consequent.span();
        return (id.name == check.name).then_some((
            id.span.start,
            check.span.start,
            body.start..body.end,
        ));
    }
    // Falling through an exit for `!row || other` proves the row exists.
    // The other condition can reject more rows, never admit a missing one.
    let condition = match unwrap_ts_wrappers(&test.test) {
        Expression::LogicalExpression(expr)
            if expr.operator == oxc_ast::ast::LogicalOperator::Or =>
        {
            unwrap_ts_wrappers(&expr.left)
        }
        condition => condition,
    };
    let Expression::UnaryExpression(u) = condition else {
        return None;
    };
    let Expression::Identifier(check) = unwrap_ts_wrappers(&u.argument) else {
        return None;
    };
    if u.operator != UnaryOperator::LogicalNot || id.name != check.name || test.alternate.is_some()
    {
        return None;
    }
    let exit = match &test.consequent {
        Statement::BlockStatement(b) => {
            let (last, prefix) = b.body.split_last()?;
            if !prefix
                .iter()
                .all(|s| matches!(s, Statement::ExpressionStatement(_)))
            {
                return None;
            }
            last
        }
        s => s,
    };
    matches!(
        exit,
        Statement::ReturnStatement(_)
            | Statement::ThrowStatement(_)
            | Statement::ContinueStatement(_)
    )
    .then_some((id.span.start, check.span.start, test.span.end..u32::MAX))
}

fn literal(expr: &Expression<'_>) -> Option<String> {
    let Expression::StringLiteral(value) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    Some(value.value.as_str()?.to_owned())
}
