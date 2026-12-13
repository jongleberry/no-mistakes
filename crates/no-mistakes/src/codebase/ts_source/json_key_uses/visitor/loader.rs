use super::KeyVisitor;
use oxc_ast::{ast::*, AstKind};
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;

impl<'a> KeyVisitor<'a, '_> {
    /// An injected loader can also be called require. Exclude a formatter
    /// only when every invocation passes the global String function.
    pub(super) fn string_formatter(&self, id: &IdentifierReference<'a>) -> bool {
        let Some((name, position)) = self.local_parameter(id) else {
            return false;
        };
        let semantic = self.bindings.semantic;
        let nodes = semantic.nodes();
        let mut references = semantic.scoping().get_resolved_references(name).peekable();
        references.peek().is_some() && references.all(|reference| {
            let node = reference.node_id();
            nodes.parent_kind(node).as_call_expression().is_some_and(|call| {
                call.callee.span() == nodes.kind(node).span()
                    && !call.arguments.iter().take(position).any(Argument::is_spread)
                    && matches!(call.arguments.get(position).and_then(Argument::as_expression),
                        Some(Expression::Identifier(arg)) if arg.name == "String" && self.bindings.symbol(arg).is_none())
            })
        })
    }

    fn local_parameter(&self, id: &IdentifierReference<'a>) -> Option<(SymbolId, usize)> {
        let symbol = self.bindings.symbol(id)?;
        let parameter = self.bindings.declaration(symbol).as_formal_parameter()?;
        let semantic = self.bindings.semantic;
        let nodes = semantic.nodes();
        let owner = nodes.parent_id(nodes.parent_id(parameter.node_id.get()));
        let function = nodes.kind(owner).as_function()?;
        if !function.is_declaration()
            || !matches!(
                nodes.parent_kind(owner),
                AstKind::Program(_) | AstKind::BlockStatement(_)
            )
            || parameter.initializer.is_some()
            || semantic.scoping().symbol_is_mutated(symbol)
        {
            return None;
        }
        let position = function
            .params
            .items
            .iter()
            .position(|p| p.node_id.get() == parameter.node_id.get())?;
        Some((function.id.as_ref()?.symbol_id(), position))
    }
}
