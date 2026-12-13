use super::KeyVisitor;
use oxc_ast::ast::*;
use oxc_ast_visit::walk;
use oxc_span::{GetSpan, Span};

impl<'a> KeyVisitor<'a, '_> {
    pub(super) fn with_definition(
        &mut self,
        id: &BindingIdentifier<'a>,
        initializer: Option<Span>,
        visit: impl FnOnce(&mut Self),
    ) {
        let outer = self.enclosing_accessor;
        let previous_initializer = self.accessor_initializer;
        // Nested readers can escape through namespace members that callers
        // cannot trace to a local export. Keep those catalog reads opaque.
        let scope = self.bindings.semantic.scoping();
        self.enclosing_accessor = (scope.symbol_scope_id(id.symbol_id()) == scope.root_scope_id()
            && self.index.accessors.contains(id.name.as_str()))
        .then_some((id.name.as_str(), id.symbol_id()));
        self.accessor_initializer = initializer;
        visit(self);
        self.enclosing_accessor = outer;
        self.accessor_initializer = previous_initializer;
    }

    pub(super) fn walk_variable(&mut self, variable: &VariableDeclarator<'a>) {
        if let BindingPattern::BindingIdentifier(id) = &variable.id {
            if self.index.accessors.contains(id.name.as_str())
                && self.bindings.is_callable_definition(id.symbol_id())
            {
                let initializer = variable
                    .init
                    .as_ref()
                    .map(|init| init.get_inner_expression().span());
                self.with_definition(id, initializer, |visitor| {
                    walk::walk_variable_declarator(visitor, variable);
                });
                return;
            }
        }
        walk::walk_variable_declarator(self, variable);
    }
}
