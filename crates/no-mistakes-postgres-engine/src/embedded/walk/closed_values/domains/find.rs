mod alias;
pub(super) mod choice;
mod local;
use super::{
    unwrap_ts_wrappers, BinaryOperator, BindingPattern, CallExpression, Expression, Statement,
    UnaryOperator,
};
use no_mistakes_ts_facts::ast::js_literal;
type FindShape<'a> = ((u32, u32), &'a str, &'a str, Option<Vec<String>>);
pub(super) fn shape<'a, 'b>(
    c: &'a CallExpression<'b>,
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
    let Expression::StaticMemberExpression(field) = unwrap_ts_wrappers(&b.left) else {
        return None;
    };
    let Expression::Identifier(obj) = unwrap_ts_wrappers(&field.object) else {
        return None;
    };
    if f.r#async || obj.name != id.name || b.operator != BinaryOperator::StrictEquality {
        return None;
    }
    let Expression::Identifier(xs) = unwrap_ts_wrappers(&m.object) else {
        return None;
    };
    Some((
        (xs.span.start, obj.span.start),
        xs.name.as_str(),
        field.property.name.as_str(),
        match unwrap_ts_wrappers(&b.right) {
            Expression::ConditionalExpression(c) if choice::selector(c)? != id.name.as_str() => {
                let (Expression::StringLiteral(a), Expression::StringLiteral(b)) = (
                    unwrap_ts_wrappers(&c.consequent),
                    unwrap_ts_wrappers(&c.alternate),
                ) else {
                    return None;
                };
                Some(choose(
                    c,
                    [js_literal(a).into_owned(), js_literal(b).into_owned()],
                )?)
            }
            Expression::StringLiteral(key) => Some(vec![js_literal(key).into_owned()]),
            Expression::Identifier(key) if key.name != id.name => {
                resolve(key.name.as_str()).map(|s| vec![s])
            }
            Expression::Identifier(_) => None,
            _ => return None,
        },
    ))
}

pub(super) fn guard(first: &Statement<'_>, second: &Statement<'_>) -> Option<(u32, u32, u32)> {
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
    let Expression::UnaryExpression(u) = unwrap_ts_wrappers(&test.test) else {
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
        Statement::BlockStatement(b) => b.body.first()?,
        s => s,
    };
    matches!(
        exit,
        Statement::ReturnStatement(_)
            | Statement::ThrowStatement(_)
            | Statement::ContinueStatement(_)
    )
    .then_some((id.span.start, check.span.start, test.span.end))
}
