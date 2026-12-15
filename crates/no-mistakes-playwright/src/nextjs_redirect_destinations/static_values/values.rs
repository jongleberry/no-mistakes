use super::{
    static_property_key_name, unwrap_ts_wrappers, Arc, ArrayExpressionElement, BTreeMap, BTreeSet,
    Environment, Evaluator, Expression, GetSpan, GetterState, ObjectMethodKind, ObjectPropertyKind,
    Value,
};
impl Evaluator {
    pub(super) fn template(
        &mut self,
        template: &oxc_ast::ast::TemplateLiteral<'_>,
        env: &Environment,
        depth: usize,
    ) -> Value {
        let mut value = String::new();
        for (index, quasi) in template.quasis.iter().enumerate() {
            let Some(_) = quasi.value.cooked.as_ref() else {
                return Value::Unknown;
            };
            let text = no_mistakes_ts_facts::ast::template_quasi_text(quasi);
            if value.len().saturating_add(text.len()) > 65536 {
                return Value::Unknown;
            }
            value.push_str(&text);
            if let Some(expr) = template.expressions.get(index) {
                let Value::String(part) = self.expression(expr, env, depth) else {
                    return Value::Unknown;
                };
                if value.len().saturating_add(part.len()) > 65536 {
                    return Value::Unknown;
                }
                value.push_str(&part);
            }
        }
        Value::String(value)
    }
    pub(super) fn array(
        &mut self,
        array: &oxc_ast::ast::ArrayExpression<'_>,
        env: &Environment,
        depth: usize,
    ) -> Value {
        let mut values = Vec::new();
        for element in &array.elements {
            if self.remaining == 0 || values.len() > 4096 {
                values.push(Value::Unknown);
                break;
            }
            if let ArrayExpressionElement::SpreadElement(spread) = element {
                if self.literals_only {
                    values.push(Value::Unknown);
                    continue;
                }
                match self.expression(&spread.argument, env, depth) {
                    Value::Array(spread) => values.extend(spread.iter().cloned()),
                    _ => values.push(Value::Unknown),
                }
            } else if let Some(expr) = element.as_expression() {
                values.push(self.expression(expr, env, depth));
            } else {
                values.push(Value::Unknown);
            }
        }
        Value::Array(Arc::new(values))
    }
    pub(super) fn object(
        &mut self,
        object: &oxc_ast::ast::ObjectExpression<'_>,
        env: &Environment,
        depth: usize,
    ) -> Value {
        let mut properties = BTreeMap::new();
        let mut complete = true;
        let mut getter_keys = BTreeSet::new();
        let mut unknown_getter = false;
        for property in &object.properties {
            if self.remaining == 0 {
                complete = false;
                break;
            }
            match property {
                ObjectPropertyKind::ObjectProperty(property) => {
                    if property.key.is_computed() {
                        complete = false;
                        continue;
                    }
                    let Some(key) = static_property_key_name(&property.key) else {
                        complete = false;
                        continue;
                    };
                    if key.as_ref() == "__proto__" && !property.shorthand {
                        if !matches!(
                            unwrap_ts_wrappers(&property.value),
                            Expression::NullLiteral(_)
                        ) {
                            let prototype = self.expression(&property.value, env, depth);
                            if matches!(
                                prototype,
                                Value::Array(_) | Value::Object(_, _, _) | Value::Unknown
                            ) {
                                complete = false;
                            }
                        }
                        continue;
                    }
                    getter_keys.remove(key.as_ref());
                    properties.insert(
                        key.to_string(),
                        (
                            self.expression(&property.value, env, depth),
                            property.value.span().start,
                        ),
                    );
                }
                ObjectPropertyKind::MethodProperty(property) => {
                    if property.key.is_computed() {
                        unknown_getter |= property.kind == ObjectMethodKind::Get;
                        complete = false;
                        continue;
                    }
                    let Some(key) = static_property_key_name(&property.key) else {
                        unknown_getter |= property.kind == ObjectMethodKind::Get;
                        complete = false;
                        continue;
                    };
                    match property.kind {
                        ObjectMethodKind::Get => {
                            getter_keys.insert(key.to_string());
                        }
                        ObjectMethodKind::Method => {
                            getter_keys.remove(key.as_ref());
                        }
                        ObjectMethodKind::Set => {}
                    }
                    properties.insert(key.to_string(), (Value::Unknown, property.span.start));
                }
                ObjectPropertyKind::SpreadProperty(spread) => {
                    if self.literals_only {
                        complete = false;
                        continue;
                    }
                    match self.expression(&spread.argument, env, depth) {
                        Value::Object(values, known, source_getters) => {
                            if source_getters.live() {
                                complete = false;
                                for (key, (_, offset)) in values.iter() {
                                    properties.insert(key.clone(), (Value::Unknown, *offset));
                                }
                            } else {
                                properties.extend(
                                    values
                                        .iter()
                                        .map(|(key, value)| (key.clone(), value.clone())),
                                );
                            }
                            if known && !source_getters.live() {
                                for key in values.keys() {
                                    getter_keys.remove(key);
                                }
                            }
                            complete &= known;
                        }
                        _ => {
                            complete = false;
                            properties.clear();
                        }
                    }
                }
            }
        }
        Value::Object(
            Arc::new(properties),
            complete,
            Arc::new(GetterState {
                keys: getter_keys,
                unknown: unknown_getter,
            }),
        )
    }
}
