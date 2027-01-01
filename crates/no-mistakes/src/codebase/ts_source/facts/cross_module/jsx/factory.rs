use super::{
    render::return_expression, AstKind, Attribute, BindingPattern, Collector, Expression, Shape,
};
use oxc_ast::ast::{CallExpression, ObjectPropertyKind};
use oxc_ast_visit::Visit;

impl Collector<'_, '_> {
    pub(super) fn jsx_spread(&self, expression: &Expression<'_>) -> Shape {
        match expression.get_inner_expression() {
            Expression::CallExpression(call) => self.factory(call).unwrap_or(Shape::Unknown),
            _ => self.shape(expression),
        }
    }

    // Only direct calls. Never expand another call in a return value or argument.
    fn factory(&self, call: &CallExpression<'_>) -> Option<Shape> {
        let Expression::Identifier(id) = call.callee.get_inner_expression() else {
            return None;
        };
        let symbol = self.binding(id)?;
        let scopes = self.semantic.scoping();
        let AstKind::Function(function) = self.semantic.symbol_declaration(symbol).kind() else {
            return None;
        };
        if call.optional
            || !function.is_function_declaration()
            || function.r#async
            || function.generator
            || scopes.symbol_is_mutated(symbol)
            || !scopes.symbol_redeclarations(symbol).is_empty()
            || function.params.rest.is_some()
        {
            return None;
        }
        let result = return_expression(function.body.as_ref()?)?.get_inner_expression();
        let mut keys = Vec::new();
        match function.params.items.as_slice() {
            [] if call.arguments.is_empty() => self.collect_keys(result, None, &mut keys)?,
            [param] => {
                let BindingPattern::BindingIdentifier(binding) = &param.pattern else {
                    return None;
                };
                let symbol = binding.symbol_id.get()?;
                if scopes.get_resolved_references(symbol).count() != 1 {
                    return None;
                }
                // Even without a named read, arguments[0] or eval can change the object.
                let mut indirect = IndirectAccess(false);
                indirect.visit_expression(result);
                if indirect.0 {
                    return None;
                }
                let input = match call.arguments.as_slice() {
                    [] => param.initializer.as_deref()?,
                    [argument] => argument.as_expression()?,
                    _ => return None,
                };
                self.collect_keys(input.get_inner_expression(), None, &mut keys)?;
                self.collect_keys(result, Some(symbol), &mut keys)?;
            }
            _ => return None,
        }
        Some(Shape::Object(keys))
    }
}

struct IndirectAccess(bool);

impl<'a> Visit<'a> for IndirectAccess {
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        self.0 |= matches!(id.name.as_str(), "arguments" | "eval");
    }
}

impl Collector<'_, '_> {
    fn collect_keys(
        &self,
        expression: &Expression<'_>,
        mut parameter: Option<oxc_semantic::SymbolId>,
        keys: &mut Vec<Attribute>,
    ) -> Option<()> {
        let Expression::ObjectExpression(object) = expression else {
            return None;
        };
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(prop) => {
                    let name = prop.key.static_name()?;
                    let key = name.as_str()?;
                    if key == "__proto__" {
                        return None;
                    }
                    keys.push(Attribute::Key(key.to_owned()));
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let Expression::Identifier(id) = spread.argument.get_inner_expression() else {
                        return None;
                    };
                    if self.binding(id)? != parameter.take()? {
                        return None;
                    }
                }
                _ => return None,
            }
        }
        parameter.is_none().then_some(())
    }
}
