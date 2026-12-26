use super::{literal, Collector};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

impl<'a> Collector<'a> {
    pub(super) fn object(&mut self, object: &ObjectExpression<'a>) {
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                self.unknown(object.span.start);
                continue;
            };
            let Some(name) = super::super::const_values::property_name(&property.key) else {
                self.unknown(property.span.start);
                continue;
            };
            match name.as_str() {
                "experimental" => {
                    if let Expression::ObjectExpression(nested) = &property.value {
                        self.object(nested);
                    } else {
                        self.unknown(property.span.start);
                    }
                }
                "cacheComponents" if !literal(&property.value) => {
                    self.unknown(property.span.start);
                }
                _ => {}
            }
        }
    }
}
