//! `list.map(name => text).join('sep')` inside a helper.
use super::super::{Columns, Expr, Stmt};
use super::{expr, Scope};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression};

/// The list, the callback and the separator of a join, or `None` for a
/// receiver this model does not follow.
pub(super) fn lower(scope: &mut Scope<'_, '_>, call: &CallExpression<'_>) -> Option<Columns> {
    let [Argument::StringLiteral(separator)] = call.arguments.as_slice() else {
        return None;
    };
    let (list, map) = match receiver(call, "join")? {
        Expression::CallExpression(map) => (receiver(map, "map")?, Some(callback(scope, map)?)),
        list => (list, None),
    };
    if !matches!(
        list,
        Expression::Identifier(_) | Expression::ArrayExpression(_)
    ) {
        return None;
    }
    Some(Columns {
        list: expr::lower(scope, list),
        map,
        separator: no_mistakes_ts_facts::ast::js_literal(separator).into_owned(),
    })
}

fn receiver<'e, 'a>(call: &'e CallExpression<'a>, method: &str) -> Option<&'e Expression<'a>> {
    match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member)
            if !call.optional && !member.optional && member.property.name == method =>
        {
            Some(unwrap_ts_wrappers(&member.object))
        }
        _ => None,
    }
}

/// The parameter and body of a callback that builds a value or calls a formatter.
fn callback(scope: &mut Scope<'_, '_>, call: &CallExpression<'_>) -> Option<(String, Expr)> {
    let [argument] = call.arguments.as_slice() else {
        return None;
    };
    let Expression::ArrowFunctionExpression(arrow) = unwrap_ts_wrappers(argument.as_expression()?)
    else {
        return None;
    };
    let [param] = arrow.params.items.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(name) = &param.pattern else {
        return None;
    };
    if arrow.r#async || arrow.params.rest.is_some() || param.initializer.is_some() {
        return None;
    }
    let body = arrow.body.as_expression()?;
    let mark = scope.declared.len();
    scope.declared.push(name.name.to_string());
    let value = expr::lower(scope, body);
    scope.declared.truncate(mark);
    // A formatter is evaluated by the ordinary helper interpreter, with
    // only known strings. It cannot receive the list or a builder.
    let formatter = matches!(&value, Expr::Call(_, args, _) if args.iter().all(|arg| {
        matches!(arg, Expr::Ident(_) | Expr::Lit(_))
    }));
    (formatter || builds_a_value(&value)).then(|| (name.name.to_string(), value))
}

/// Literals, names, templates and choices between them. A call may do anything.
fn builds_a_value(value: &Expr) -> bool {
    match value {
        Expr::Lit(_)
        | Expr::Bool(_)
        | Expr::Null
        | Expr::Undefined
        | Expr::Num
        | Expr::Number(_)
        | Expr::Ident(_) => true,
        Expr::Template(_, holes) => holes.iter().all(|(hole, _)| builds_a_value(hole)),
        Expr::Not(inner) => builds_a_value(inner),
        Expr::Cond(test, then, otherwise) => [test, then, otherwise]
            .into_iter()
            .all(|value| builds_a_value(value)),
        Expr::And(left, right)
        | Expr::Or(left, right)
        | Expr::Nullish(left, right)
        | Expr::Add(left, right)
        | Expr::Eq(left, right, ..) => builds_a_value(left) && builds_a_value(right),
        _ => false,
    }
}

/// Whether a body returns a join, directly or through a local constant.
pub(super) fn returned(body: &[Stmt]) -> bool {
    fn walk<'a>(body: &'a [Stmt], names: &mut Vec<&'a str>) -> bool {
        body.iter().any(|statement| match statement {
            Stmt::Let(name, value) => {
                if joins(value, names) {
                    names.push(name);
                }
                false
            }
            Stmt::Return(Some(value), _) => joins(value, names),
            Stmt::If(_, then, otherwise) => walk(then, names) || walk(otherwise, names),
            _ => false,
        })
    }
    walk(body, &mut Vec::new())
}

fn joins(value: &Expr, names: &[&str]) -> bool {
    match value {
        Expr::Join(..) => true,
        Expr::Ident(name) => names.contains(&name.as_str()),
        Expr::Cond(_, then, otherwise) => joins(then, names) || joins(otherwise, names),
        _ => false,
    }
}
