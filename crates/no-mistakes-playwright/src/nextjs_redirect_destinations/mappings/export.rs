use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentTarget, BindingPattern, Expression, ObjectExpression, Program, Statement,
    VariableDeclarationKind,
};
use oxc_syntax::operator::AssignmentOperator;

// For a named export require the declaration immediately before the export.
// Intervening statements or a later write can mutate even a const object.
pub(super) fn exported<'a>(program: &'a Program<'a>) -> Option<&'a ObjectExpression<'a>> {
    let (last, prefix) = program.body.split_last()?;
    let expr = match last {
        Statement::ExportDefaultDeclaration(export) => export.declaration.as_expression()?,
        Statement::ExpressionStatement(stmt) => {
            let Expression::AssignmentExpression(assign) = &stmt.expression else {
                return None;
            };
            let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
                return None;
            };
            if assign.operator != AssignmentOperator::Assign
                || member.property.name != "exports"
                || !matches!(&member.object, Expression::Identifier(id) if id.name == "module")
            {
                return None;
            }
            &assign.right
        }
        _ => return None,
    };
    let expr = match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => adjacent_const(prefix, id.name.as_str())?,
        Expression::CallExpression(call) => unwrap_ts_wrappers(transparent_argument(call, prefix)?),
        other => other,
    };
    match expr {
        Expression::ObjectExpression(obj) => Some(obj),
        _ => None,
    }
}

fn adjacent_const<'a>(prefix: &'a [Statement<'a>], name: &str) -> Option<&'a Expression<'a>> {
    let Statement::VariableDeclaration(var) = prefix.last()? else {
        return None;
    };
    let [decl] = var.declarations.as_slice() else {
        return None;
    };
    if var.kind != VariableDeclarationKind::Const
        || !matches!(&decl.id, BindingPattern::BindingIdentifier(binding) if binding.name == name)
    {
        return None;
    }
    Some(unwrap_ts_wrappers(decl.init.as_ref()?))
}

fn transparent_argument<'a>(
    call: &'a oxc_ast::ast::CallExpression<'a>,
    prefix: &'a [Statement<'a>],
) -> Option<&'a Expression<'a>> {
    let Expression::Identifier(name) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let [argument] = call.arguments.as_slice() else {
        return None;
    };
    let Expression::ArrowFunctionExpression(arrow) = adjacent_const(prefix, name.name.as_str())?
    else {
        return None;
    };
    let [param] = arrow.params.items.as_slice() else {
        return None;
    };
    if arrow.r#async || arrow.params.rest.is_some() || param.initializer.is_some() {
        return None;
    }
    let BindingPattern::BindingIdentifier(binding) = &param.pattern else {
        return None;
    };
    let Expression::Identifier(result) = unwrap_ts_wrappers(arrow.body.as_expression()?) else {
        return None;
    };
    if result.name != binding.name {
        return None;
    }
    argument.as_expression()
}
