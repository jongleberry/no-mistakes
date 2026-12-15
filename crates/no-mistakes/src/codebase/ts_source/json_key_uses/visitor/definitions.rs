use super::loaders::{
    inner_call_span, inner_loader_span, object_pattern_escapes_node_module, LoaderOrigin,
};
use super::KeyVisitor;
use oxc_ast::ast::{BindingIdentifier, BindingPattern, Expression, VariableDeclarator};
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
            if let Some(init) = variable.init.as_ref() {
                if self.walk_loader_binding(variable, init) {
                    return;
                }
            }
        } else if let (BindingPattern::ObjectPattern(pattern), Some(init)) =
            (&variable.id, variable.init.as_ref())
        {
            if self.loaders.origin(self.bindings.semantic, init)
                == Some(LoaderOrigin::ModuleNamespace)
            {
                if object_pattern_escapes_node_module(pattern) {
                    self.uses.dynamic_loader = true;
                } else if matches!(init.get_inner_expression(), Expression::Identifier(_)) {
                    self.with_loader_member_object(init, |visitor| {
                        walk::walk_variable_declarator(visitor, variable);
                    });
                    return;
                }
            }
        }
        walk::walk_variable_declarator(self, variable);
    }

    fn walk_loader_binding(
        &mut self,
        variable: &VariableDeclarator<'a>,
        init: &Expression<'a>,
    ) -> bool {
        let origin = self.loaders.origin(self.bindings.semantic, init);
        if origin == Some(LoaderOrigin::Loader) {
            if let Some(span) = inner_call_span(init) {
                let outer = self.captured_factory_call.replace(span);
                walk::walk_variable_declarator(self, variable);
                self.captured_factory_call = outer;
                return true;
            }
            let outer = self.captured_loader_expr.replace(inner_loader_span(init));
            walk::walk_variable_declarator(self, variable);
            self.captured_loader_expr = outer;
            return true;
        }
        if origin == Some(LoaderOrigin::Factory) {
            let outer = self.captured_loader_expr.replace(inner_loader_span(init));
            walk::walk_variable_declarator(self, variable);
            self.captured_loader_expr = outer;
            return true;
        }
        if origin == Some(LoaderOrigin::ModuleNamespace)
            && matches!(init.get_inner_expression(), Expression::Identifier(_))
        {
            self.with_loader_member_object(init, |visitor| {
                walk::walk_variable_declarator(visitor, variable);
            });
            return true;
        }
        false
    }
}
