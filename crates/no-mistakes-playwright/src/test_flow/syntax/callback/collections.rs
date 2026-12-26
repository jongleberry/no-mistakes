use oxc_ast::{
    ast::{BindingPattern, CallExpression, Expression},
    AstKind,
};
use oxc_semantic::{Semantic, SymbolId};

/// Trust the receiver's initializer, never a method name on an arbitrary object.
/// The visitor still checks operations nested in each argument.
pub(super) fn local_write(call: &CallExpression<'_>, semantic: &Semantic<'_>) -> Option<SymbolId> {
    let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
        return None;
    };
    let Expression::Identifier(receiver) = member.object.get_inner_expression() else {
        return None;
    };
    let scope = semantic.scoping();
    let symbol = receiver
        .reference_id
        .get()
        .and_then(|id| scope.get_reference(id).symbol_id())?;
    if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
        return None;
    }
    let AstKind::VariableDeclarator(decl) = semantic.symbol_declaration(symbol).kind() else {
        return None;
    };
    if !matches!(decl.id, BindingPattern::BindingIdentifier(_)) {
        return None;
    }
    let method = member.property.name.as_str();
    let supported = match decl.init.as_ref().map(Expression::get_inner_expression) {
        Some(Expression::ArrayExpression(_)) => matches!(method, "push" | "unshift"),
        Some(Expression::NewExpression(new)) => {
            let Expression::Identifier(id) = new.callee.get_inner_expression() else {
                return None;
            };
            matches!(
                (id.name.as_str(), method),
                ("Array", "push" | "unshift") | ("Set", "add") | ("Map", "set")
            ) && super::builtins::is_unshadowed_global(id, semantic)
        }
        _ => false,
    };
    supported.then_some(symbol)
}
