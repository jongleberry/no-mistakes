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

/// A stable binding alone does not protect its methods. Only recognized writes and
/// plain logging keep the receiver local. An alias can replace a method too.
pub(super) fn keeps_methods(symbol: SymbolId, semantic: &Semantic<'_>) -> bool {
    let nodes = semantic.nodes();
    semantic.symbol_references(symbol).all(|reference| {
        let id = reference.node_id();
        match nodes.parent_kind(id) {
            AstKind::CallExpression(call) => super::console_method(call, semantic).is_some(),
            AstKind::StaticMemberExpression(property)
                if matches!(property.property.name.as_str(), "push" | "unshift" | "add" | "set") => {
                let member = nodes.parent_id(id);
                matches!(nodes.parent_kind(member), AstKind::CallExpression(call)
                    if matches!(&call.callee, Expression::StaticMemberExpression(callee) if callee.node_id() == member))
            }
            _ => false,
        }
    })
}
