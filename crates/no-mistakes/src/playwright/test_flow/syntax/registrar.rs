use super::{Expression, ImportRef, Syntax};

impl Syntax<'_, '_> {
    pub fn bound_registrar_factory(&self, callee: &Expression<'_>) -> Option<ImportRef> {
        let Expression::Identifier(binding) = callee.get_inner_expression() else {
            return None;
        };
        let symbol = self.symbol(binding)?;
        let scope = self.semantic.scoping();
        if !scope.symbol_flags(symbol).is_const_variable() {
            return None;
        }
        let declaration = self
            .semantic
            .nodes()
            .kind(scope.symbol_declaration(symbol))
            .as_variable_declarator()?;
        let Expression::CallExpression(factory) = declaration.init.as_ref()?.get_inner_expression()
        else {
            return None;
        };
        if factory.optional || !declaration.id.is_binding_identifier() {
            return None;
        }
        let Expression::Identifier(import) = factory.callee.get_inner_expression() else {
            return None;
        };
        self.imports.get(&self.symbol(import)?).cloned()
    }
}
