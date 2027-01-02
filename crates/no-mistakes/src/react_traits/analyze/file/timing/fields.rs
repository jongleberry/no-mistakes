//! Instance initializers execute with construction. Only the value expression
//! moves to that scope, so computed keys and static code stay at declaration.
use super::Timing;
use oxc_ast::ast::{Class, ClassElement, Expression};
use oxc_span::{GetSpan, Span};

impl<'a> Timing<'a> {
    pub(super) fn register_fields(&mut self, class: &'a Class<'a>) {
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
            if let Some(name) = key
                .static_name()
                .and_then(|key| key.as_str().map(str::to_owned))
            {
                self.instances
                    .fields
                    .entry(class.span)
                    .or_default()
                    .insert(name, value);
            }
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
                    // The initializer produces a value. Constructing it does not
                    // consume the callbacks stored inside that value.
                    self.handled(value);
                    self.fields.insert(value.span(), element.span());
                    self.constructor_entry(class.span, element.span());
                }
            }
        }
    }

    pub(super) fn constructor_entry(&mut self, class: Span, entry: Span) {
        self.renders.entry(class).or_default().push(entry);
        self.constructors.entry(class).or_default().push(entry);
    }

    pub(super) fn enter_field(&mut self, span: Span) {
        if let Some(&field) = self.fields.get(&span) {
            self.functions.push(span);
            self.parents.insert(field, self.owner);
            self.params.insert(field, Vec::new());
            self.owner = Some(field);
        }
    }
}
