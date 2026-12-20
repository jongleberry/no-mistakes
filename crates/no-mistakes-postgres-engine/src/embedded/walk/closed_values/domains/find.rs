mod alias;
pub(super) mod choice;
mod local;
use super::{
    unwrap_ts_wrappers, BinaryOperator, BindingPattern, CallExpression, Expression, Statement,
    UnaryOperator,
};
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
        Expression::Identifier(_) => Some(None),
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
    let (obj, field) = subject(&b.left)?;
    if f.r#async || obj.name != id.name || b.operator != BinaryOperator::StrictEquality {
        return None;
    }
    let Expression::Identifier(xs) = unwrap_ts_wrappers(&m.object) else {
        return None;
    };
    Some((
        (xs.span.start, obj.span.start),
        xs.name.as_str(),
        field,
        rhs_keys(&b.right, id.name.as_str(), resolve, choose)?,
    ))
}

pub(super) fn guarded_receiver<'a>(
    first: &'a Statement<'a>,
    second: &'a Statement<'a>,
) -> Option<&'a str> {
    guard(first, second)?;
    let Statement::VariableDeclaration(decl) = first else {
        return None;
    };
    if !decl.kind.is_const() {
        return None;
    }
    let [item] = decl.declarations.as_slice() else {
        return None;
    };
    let Expression::CallExpression(call) = item.init.as_ref().map(unwrap_ts_wrappers)? else {
        return None;
    };
    let (_, xs, _, _) = shape(call, |_| None, |_, keys| Some(keys.into()))?;
    Some(xs)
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
    .then_some((id.span.start, check.span.start, test.span.end))
}

fn literal(expr: &Expression<'_>) -> Option<String> {
    let Expression::StringLiteral(value) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    Some(value.value.as_str()?.to_owned())
}
