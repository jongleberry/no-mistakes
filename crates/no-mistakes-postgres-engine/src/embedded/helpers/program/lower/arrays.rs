//! Normalize fresh local arrays before the helper interpreter runs.
use super::super::{Expr, Stmt};
use super::{expr, Scope};
use no_mistakes_ts_facts::{
    derived_arrays::{expression_values, Ctx, Val, Vals},
    syntax_helpers::unwrap_ts_wrappers,
};
use oxc_ast::ast::{Argument, Expression, Statement};

/// With no intervening reads or aliases the two statements are equivalent
/// to initializing the list from a conditional expression.
pub(super) fn optional_push(
    scope: &mut Scope<'_, '_>,
    first: &Statement<'_>,
    next: &Statement<'_>,
) -> Option<Stmt> {
    let Statement::VariableDeclaration(decl) = first else {
        return None;
    };
    let [d] = decl.declarations.as_slice() else {
        return None;
    };
    let name = d.id.get_binding_identifier()?.name.as_str();
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(d.init.as_ref()?) else {
        return None;
    };
    let Statement::IfStatement(branch) = next else {
        return None;
    };
    let Expression::Identifier(test) = unwrap_ts_wrappers(&branch.test) else {
        return None;
    };
    let Statement::ExpressionStatement(stmt) = &branch.consequent else {
        return None;
    };
    let Expression::CallExpression(call) = unwrap_ts_wrappers(&stmt.expression) else {
        return None;
    };
    let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let [arg @ Argument::StringLiteral(_)] = call.arguments.as_slice() else {
        return None;
    };
    if !decl.kind.is_const()
        || !array.elements.is_empty()
        || scope.is_declared(name)
        || branch.alternate.is_some()
        || test.name == name
        || !scope.params.iter().any(|p| p == test.name.as_str())
        || call.optional
        || m.optional
        || m.property.name != "push"
        || !matches!(&m.object,Expression::Identifier(id) if id.name==name)
    {
        return None;
    }
    let item = expr::lower(scope, arg.as_expression()?);
    scope.declared.push(name.to_owned());
    Some(Stmt::Let(
        name.to_owned(),
        Expr::Cond(
            Box::new(Expr::Ident(test.name.to_string())),
            Box::new(Expr::Array(vec![item])),
            Box::new(Expr::Array(vec![])),
        ),
    ))
}

/// A pure map over an inline array needs no module bindings.
pub(super) fn mapped_literals(scope: &Scope<'_, '_>, init: &Expression<'_>) -> Option<Expr> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(init) else {
        return None;
    };
    let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if m.property.name != "map" || !matches!(&m.object, Expression::ArrayExpression(_)) {
        return None;
    }
    let vals = Vals::default();
    let ctx = Ctx::new(&vals, scope.ctx.source).with_object_shadowed(true);
    let values = expression_values(init, &ctx).ok()?;
    if values.len() > 64 || ctx.had_opaque() {
        return None;
    }
    values
        .into_iter()
        .map(|v| {
            let Val::Str(value) = v else { return None };
            let mark = scope.mark(call.span);
            Some(Expr::Lit(
                crate::embedded::walk::resolve::functions::provenance::RecoveredSql {
                    positions: Default::default(),
                    origins: vec![mark.origin; value.len()],
                    line: mark.line,
                    sql: value,
                    invocations: Default::default(),
                },
            ))
        })
        .collect::<Option<_>>()
        .map(Expr::Array)
}
