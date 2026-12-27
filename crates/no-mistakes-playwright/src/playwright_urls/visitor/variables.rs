use super::{project_base, Receivers, UrlVisitor};

impl UrlVisitor<'_, '_> {
    pub(super) fn remember_declaration(
        &mut self,
        declaration: &oxc_ast::ast::VariableDeclarator<'_>,
    ) {
        use oxc_ast::ast::{BindingPattern, Expression};
        if let BindingPattern::BindingIdentifier(binding) = &declaration.id {
            if let Some(value) = declaration
                .init
                .as_ref()
                .map(Expression::get_inner_expression)
            {
                if let Some(id) = binding.symbol_id.get() {
                    self.test_bindings.remember(id, value, self.scope);
                }
                let classify = |bindings: &Receivers, inherit| {
                    project_base::derived_test(value, bindings, self.scope, inherit)
                };
                if classify(&self.test_bindings, false) {
                    if classify(&self.project_bindings, true) {
                        self.project_bindings.direct.extend(binding.symbol_id.get());
                    }
                    self.test_bindings.direct.extend(binding.symbol_id.get());
                }
            }
        }
    }
}
