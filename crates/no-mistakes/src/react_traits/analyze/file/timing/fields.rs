//! Instance initializers execute with construction. Only the value expression
//! moves to that scope, so computed keys and static code stay at declaration.
use super::Timing;
use oxc_ast::ast::{Class, ClassElement, Expression};
use oxc_span::{GetSpan, Span};

impl Timing<'_> {
    pub(super) fn register_fields(&mut self, class: &Class<'_>) {
        for element in &class.body.body {
            let (key, value) = match element {
                ClassElement::PropertyDefinition(field) if !field.r#static => {
                    (&field.key, &field.value)
                }
                ClassElement::AccessorProperty(field) if !field.r#static => {
                    (&field.key, &field.value)
                }
                _ => continue,
            };
            let Some(value) = value else { continue };
            let inner = value.get_inner_expression();
            match inner {
                Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
                    self.handled(inner);
                    if key.is_specific_static_name("render") {
                        self.renders
                            .entry(class.span)
                            .or_default()
                            .push(inner.span());
                    }
                }
                _ => {
                    self.fields.insert(value.span(), class.span);
                }
            }
        }
    }

    pub(super) fn enter_field(&mut self, span: Span) {
        if let Some(class) = self.fields.remove(&span) {
            self.renders.entry(class).or_default().push(span);
            self.functions.push(span);
            self.parents.insert(span, self.owner);
            self.params.insert(span, Vec::new());
            self.owner = Some(span);
        }
    }
}
