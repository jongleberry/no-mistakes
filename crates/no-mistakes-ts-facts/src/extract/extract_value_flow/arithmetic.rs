use oxc_ast::ast::{
    ArrowFunctionBody, AssignmentTarget, BindingPattern, Expression, Function, Statement,
    VariableDeclarationKind,
};

// Only primitive arithmetic on a private local. Member reads, coercion of
// unknown inputs and calls can all run arbitrary user code.
pub(super) fn factory(function: &Function<'_>) -> bool {
    if !function.is_function_declaration()
        || function.r#async
        || function.generator
        || function.params.has_parameter()
    {
        return false;
    }
    let Some(body) = &function.body else {
        return false;
    };
    let [Statement::VariableDeclaration(var), Statement::ReturnStatement(ret)] =
        body.statements.as_slice()
    else {
        return false;
    };
    let [local] = var.declarations.as_slice() else {
        return false;
    };
    let BindingPattern::BindingIdentifier(id) = &local.id else {
        return false;
    };
    let Some(Expression::ArrowFunctionExpression(arrow)) = &ret.argument else {
        return false;
    };
    if var.kind != VariableDeclarationKind::Let
        || !matches!(local.init, Some(Expression::NumericLiteral(_)))
        || arrow.r#async
        || arrow.params.has_parameter()
    {
        return false;
    }
    let ArrowFunctionBody::FunctionBody(block) = &arrow.body else {
        return false;
    };
    let Some((Statement::ReturnStatement(result), updates)) = block.statements.split_last() else {
        return false;
    };
    let name = id.name.as_str();
    result.argument.as_ref().is_some_and(|value| numeric(value, name)) && updates.iter().all(|statement| {
        let Statement::ExpressionStatement(stmt) = statement else { return false };
        let Expression::AssignmentExpression(assign) = &stmt.expression else { return false };
        matches!(&assign.left, AssignmentTarget::AssignmentTargetIdentifier(target) if target.name == name)
            && numeric(&assign.right, name)
    })
}

fn numeric(expr: &Expression<'_>, name: &str) -> bool {
    match expr.get_inner_expression() {
        Expression::NumericLiteral(_) => true,
        Expression::Identifier(id) => id.name == name,
        Expression::BinaryExpression(binary) => {
            binary.operator.is_arithmetic()
                && numeric(&binary.left, name)
                && numeric(&binary.right, name)
        }
        _ => false,
    }
}
