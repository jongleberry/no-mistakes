use super::{Evaluator, Kind, Value};
use no_mistakes_ts_facts::ast::js_literal;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, ObjectExpression, ObjectPropertyKind, PropertyKey,
};
use std::collections::BTreeMap;

fn property_key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::StaticStringLiteral(literal) | PropertyKey::StringLiteral(literal) => {
            Some(js_literal(literal).into_owned())
        }
        _ => None,
    }
}

impl Evaluator<'_, '_> {
    pub(super) fn object(&mut self, object: &ObjectExpression<'_>) -> Kind {
        let mut properties = BTreeMap::new();
        let mut opaque = false;
        for property in &object.properties {
            match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    let name = property_key_name(&property.key);
                    match name {
                        Some(name) if !property.key.is_computed() => {
                            properties.insert(name, self.eval(&property.value));
                        }
                        _ => {
                            properties.clear();
                            opaque = true;
                        }
                    }
                }
                ObjectPropertyKind::MethodProperty(property) => {
                    let name = property_key_name(&property.key);
                    match name {
                        Some(name) if !property.key.is_computed() => {
                            properties.remove(&name);
                            opaque = true;
                        }
                        _ => {
                            properties.clear();
                            opaque = true;
                        }
                    }
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    let evaluated = if let Some(value) =
                        self.folded_spread(&spread.argument, &properties, opaque)
                    {
                        value
                    } else {
                        self.eval(&spread.argument)
                    };
                    match evaluated.kind {
                        Kind::Object(fields, unknown) => {
                            if unknown {
                                properties.clear();
                                opaque = true;
                            }
                            properties.extend(fields);
                        }
                        _ => {
                            properties.clear();
                            opaque = true;
                        }
                    }
                }
            }
        }
        Kind::Object(properties, opaque)
    }

    pub(super) fn array(&mut self, array: &ArrayExpression<'_>) -> Kind {
        let mut elements = Vec::new();
        for element in &array.elements {
            match element {
                ArrayExpressionElement::SpreadElement(spread) => {
                    match self.eval(&spread.argument).kind {
                        Kind::Array(values) => elements.extend(values),
                        _ => elements.push(self.eval(&spread.argument).unknown()),
                    }
                }
                ArrayExpressionElement::Elision(elision) => elements.push(Value {
                    kind: Kind::Unknown,
                    file: self.path.to_path_buf(),
                    line: self.line(elision.span.start),
                }),
                _ => {
                    if let Some(expression) = element.as_expression() {
                        elements.push(self.eval(expression));
                    }
                }
            }
        }
        Kind::Array(elements)
    }
}
