//! Recognize a closed sequence of paired value and predicate pushes. Checking
//! the entire body rules out aliases, intervening writes and escaping arrays.
use super::super::{BoundFilter, Entry, Expr, Stmt};
use super::Scope;
use oxc_ast::ast::{BinaryOperator, Expression, IfStatement, Statement};

pub(super) fn normalize(scope: &Scope<'_, '_>, source: &[Statement<'_>], body: &mut [Stmt]) {
    let [initial, empty, branches @ .., text, result] = body else {
        return;
    };
    if branches.is_empty() || source.len() != branches.len() + 4 {
        return;
    }
    let (Stmt::Let(values, Expr::Array(seed)), Stmt::Let(filters, Expr::Array(items))) =
        (initial, empty)
    else {
        return;
    };
    if !items.is_empty()
        || !seed.iter().all(|v| {
            matches!(
                v,
                Expr::Number(_) | Expr::Lit(_) | Expr::Null | Expr::Bool(_)
            )
        })
        || !source[..2].iter().all(fresh_array)
        || !returns_join(text, result, filters, values)
    {
        return;
    }
    let Some(pushes) = branches
        .iter()
        .zip(&source[2..])
        .map(|(branch, source)| paired(scope, branch, source, values, filters))
        .collect::<Option<Vec<_>>>()
    else {
        return;
    };
    for (branch, push) in branches.iter_mut().zip(pushes) {
        *branch = Stmt::BoundFilter(Box::new(push));
    }
}

fn returns_join(text: &Stmt, result: &Stmt, filters: &str, values: &str) -> bool {
    let Stmt::Let(name, Expr::Template(_, holes)) = text else {
        return false;
    };
    let [(Expr::Join(_, _, Some(columns), _), _)] = holes.as_slice() else {
        return false;
    };
    let Stmt::Return(Some(Expr::Object(props)), _) = result else {
        return false;
    };
    columns.map.is_none()
        && matches!(&columns.list, Expr::Ident(id) if id == filters)
        && matches!(props.as_slice(),
            [Entry::Prop(key, Expr::Ident(a)), Entry::Prop(other, Expr::Ident(b))]
            if key == "text" && a == name && other == "values" && b == values)
}

fn paired(
    scope: &Scope<'_, '_>,
    branch: &Stmt,
    source: &Statement<'_>,
    values: &str,
    filters: &str,
) -> Option<BoundFilter> {
    let Statement::IfStatement(stmt) = source else {
        return None;
    };
    let Statement::BlockStatement(block) = &stmt.consequent else {
        return None;
    };
    let [first, second] = block.body.as_slice() else {
        return None;
    };
    guarded_value(scope, stmt, push(first, values)?)?;
    let Expression::TemplateLiteral(template) = push(second, filters)? else {
        return None;
    };
    let [Expression::StaticMemberExpression(length)] = template.expressions.as_slice() else {
        return None;
    };
    if length.property.name != "length"
        || !matches!(&length.object, Expression::Identifier(id) if id.name == values)
    {
        return None;
    }
    let Stmt::If(test, then, _) = branch else {
        return None;
    };
    let [Stmt::Expr(Expr::Method(_, args)), Stmt::Expr(Expr::Method(_, predicate))] =
        then.as_slice()
    else {
        return None;
    };
    let [Expr::Template(pieces, holes)] = predicate.as_slice() else {
        return None;
    };
    if !pieces.first()?.sql.ends_with('$') {
        return None;
    }
    Some(BoundFilter {
        test: test.clone(),
        values: values.into(),
        filters: filters.into(),
        value: args.first()?.clone(),
        pieces: pieces.clone(),
        length: holes.first()?.1,
    })
}

fn push<'s, 'a>(stmt: &'s Statement<'a>, name: &str) -> Option<&'s Expression<'a>> {
    let Statement::ExpressionStatement(stmt) = stmt else {
        return None;
    };
    let Expression::CallExpression(call) = &stmt.expression else {
        return None;
    };
    let Expression::StaticMemberExpression(method) = &call.callee else {
        return None;
    };
    let [arg] = call.arguments.as_slice() else {
        return None;
    };
    if call.optional
        || method.optional
        || method.property.name != "push"
        || !matches!(&method.object, Expression::Identifier(id) if id.name == name)
    {
        return None;
    }
    arg.as_expression()
}

fn fresh_array(stmt: &Statement<'_>) -> bool {
    matches!(stmt, Statement::VariableDeclaration(d) if d.kind.is_const()
        && matches!(d.declarations.as_slice(), [one] if matches!(one.init, Some(Expression::ArrayExpression(_)))))
}

fn guarded_value(
    scope: &Scope<'_, '_>,
    stmt: &IfStatement<'_>,
    value: &Expression<'_>,
) -> Option<()> {
    let Expression::BinaryExpression(test) = &stmt.test else {
        return None;
    };
    let Expression::StaticMemberExpression(field) = &test.left else {
        return None;
    };
    let Expression::Identifier(param) = &field.object else {
        return None;
    };
    let Expression::Identifier(undefined) = &test.right else {
        return None;
    };
    if stmt.alternate.is_some()
        || test.operator != BinaryOperator::StrictInequality
        || undefined.name != "undefined"
        || scope.ctx.tags.locally_bound(undefined.span.start)
        || !scope.params.iter().any(|p| p == param.name.as_str())
        || !matches!(value, Expression::StaticMemberExpression(arg)
            if arg.property.name == field.property.name &&
                matches!(&arg.object, Expression::Identifier(id) if id.name == param.name))
    {
        return None;
    }
    Some(())
}
