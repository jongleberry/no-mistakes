use oxc_ast::{
    ast::{BindingPattern, CallExpression, Expression},
    AstKind,
};
use oxc_semantic::Semantic;

/// Trust the receiver's initializer, never a method name on an arbitrary object.
/// The visitor still checks operations nested in each argument.
pub(super) fn is_local_write(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> bool {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return false;
    };
    let Expression::Identifier(receiver) = member.object.get_inner_expression() else {
        return false;
    };
    let scope = semantic.scoping();
    let Some(symbol) = receiver
        .reference_id
        .get()
        .and_then(|id| scope.get_reference(id).symbol_id())
    else {
        return false;
    };
    if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
        return false;
    }
    let AstKind::VariableDeclarator(decl) = semantic.symbol_declaration(symbol).kind() else {
        return false;
    };
    if !matches!(decl.id, BindingPattern::BindingIdentifier(_)) {
        return false;
    }
    let method = member.property.name.as_str();
    match decl.init.as_ref().map(Expression::get_inner_expression) {
        Some(Expression::ArrayExpression(_)) => matches!(method, "push" | "unshift"),
        Some(Expression::NewExpression(new)) => {
            let Expression::Identifier(id) = new.callee.get_inner_expression() else {
                return false;
            };
            matches!(
                (id.name.as_str(), method),
                ("Array", "push" | "unshift") | ("Set", "add") | ("Map", "set")
            ) && super::builtins::is_unshadowed_global(id, semantic)
        }
        _ => false,
    }
}
