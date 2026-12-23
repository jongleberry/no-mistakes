//! Module objects loaded by `require()` and `await import()`.

use super::bindings::Bindings;
use super::origin::Origin;
use oxc_ast::ast::{CallExpression, Expression};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};

impl<'a> Bindings<'_, 'a> {
    /// Node's `require`, or one made by `createRequire`.
    pub(super) fn is_require(&mut self, callee: &Expression<'a>) -> bool {
        let Expression::Identifier(identifier) = callee.get_inner_expression() else {
            return false;
        };
        if identifier.name != "require" {
            return false;
        }
        let Some((_, declaration)) = self
            .symbol(identifier)
            .and_then(|symbol| self.at_run_time(symbol))
        else {
            return true;
        };
        let AstKind::VariableDeclarator(declarator) = self.semantic.nodes().kind(declaration)
        else {
            return false;
        };
        let init = declarator.init.as_ref();
        init.is_some_and(|init| self.create_require.is_loader(init))
    }

    /// The binding the name of `symbol` has when the code runs, and its first
    /// declaration that emits code. A type-only declaration emits nothing, so
    /// the name then means what it does further out; `None` is the global.
    fn at_run_time(&self, symbol: SymbolId) -> Option<(SymbolId, NodeId)> {
        let scoping = self.semantic.scoping();
        let again = scoping.symbol_redeclarations(symbol);
        let first = [self.semantic.symbol_declaration(symbol).id()];
        let emitted = if again.is_empty() {
            first.into_iter().find(|node| !self.type_only(*node))
        } else {
            again
                .iter()
                .map(|again| again.declaration)
                .find(|node| !self.type_only(*node))
        };
        if let Some(node) = emitted {
            return Some((symbol, node));
        }
        let name = scoping.symbol_ident(symbol);
        scoping
            .scope_ancestors(scoping.symbol_scope_id(symbol))
            .skip(1)
            .find_map(|scope| scoping.get_binding(scope, name))
            .and_then(|outer| self.at_run_time(outer))
    }

    /// `declare ...`, or a function signature without a body.
    fn type_only(&self, node: NodeId) -> bool {
        let nodes = self.semantic.nodes();
        match nodes.kind(node) {
            AstKind::VariableDeclarator(_) => matches!(
                nodes.parent_kind(node),
                AstKind::VariableDeclaration(declaration) if declaration.declare
            ),
            AstKind::Function(function) => function.declare || function.body.is_none(),
            _ => false,
        }
    }

    /// The module object a `require(...)` call loads.
    pub(super) fn loaded(&mut self, call: &CallExpression<'a>) -> Origin {
        if !self.is_require(&call.callee) {
            return Origin::Other;
        }
        call.arguments
            .first()
            .and_then(|argument| argument.as_expression())
            .map_or(Origin::Other, static_module)
    }
}

/// The module a static specifier names.
pub(super) fn static_module(source: &Expression<'_>) -> Origin {
    super::values::literal(source).map_or(Origin::Other, Origin::Module)
}
