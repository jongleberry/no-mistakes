use super::{call_is_smoke, suite_registrar, ImportRef, Syntax};
use oxc_ast::{ast::*, AstKind};
use oxc_semantic::{NodeId, SymbolId};

pub(in crate::playwright::test_flow) fn named_suite(
    syntax: &Syntax<'_, '_>,
    function: NodeId,
) -> Option<ImportRef> {
    let nodes = syntax.semantic.nodes();
    let symbol = function_binding(nodes.parent_kind(function), nodes.kind(function))?;
    let scoping = syntax.semantic.scoping();
    if scoping.symbol_is_mutated(symbol) {
        return None;
    }
    let mut registrar = None;
    // A direct call, escape, or registration without a smoke tag prevents
    // attributing the shared function body to a smoke suite.
    for reference in scoping.get_resolved_references(symbol) {
        let AstKind::CallExpression(call) = nodes.parent_kind(reference.node_id()) else {
            return None;
        };
        let Some(Argument::Identifier(callback)) = call.arguments.last() else {
            return None;
        };
        if callback.node_id() != reference.node_id() || !call_is_smoke(call) {
            return None;
        }
        let current = suite_registrar(syntax, call)?;
        if registrar
            .as_ref()
            .is_some_and(|previous| previous != &current)
        {
            return None;
        }
        registrar = Some(current);
    }
    registrar
}

fn function_binding(parent: AstKind<'_>, function: AstKind<'_>) -> Option<SymbolId> {
    if let AstKind::Function(function) = function {
        if function.is_declaration() {
            return function.id.as_ref()?.symbol_id.get();
        }
    }
    let AstKind::VariableDeclarator(declaration) = parent else {
        return None;
    };
    let BindingPattern::BindingIdentifier(binding) = &declaration.id else {
        return None;
    };
    binding.symbol_id.get()
}
