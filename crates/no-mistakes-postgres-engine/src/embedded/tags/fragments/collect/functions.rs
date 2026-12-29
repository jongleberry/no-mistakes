use super::super::lexical::Field;
use super::{Binding, Collector, Key, Read};
use crate::embedded::tags::fragments::lexical::may_be_replaced;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, Function, ObjectExpression, ObjectPropertyKind};
use oxc_span::GetSpan;

impl Collector<'_, '_> {
    // Exact fragment dependencies alone cannot describe an object that
    // contains a fragment. Retain every possible holder of the result.
    pub(super) fn record_sources(&mut self, key: &Key, init: &Expression<'_>) {
        self.operand_sources(key, unwrap_ts_wrappers(init));
        match unwrap_ts_wrappers(init) {
            Expression::ArrayExpression(array) => {
                let source = (false, Binding::Literal(array.span.start));
                self.record_elements(&source, array);
                self.bindings
                    .aliases
                    .entry(key.clone())
                    .or_default()
                    .push(source);
            }
            Expression::ConditionalExpression(choice) => {
                self.record_sources(key, &choice.consequent);
                self.record_sources(key, &choice.alternate);
            }
            Expression::LogicalExpression(choice) => {
                self.record_sources(key, &choice.left);
                self.record_sources(key, &choice.right);
            }
            Expression::SequenceExpression(sequence) => {
                if let Some(last) = sequence.expressions.last() {
                    self.record_sources(key, last);
                }
            }
            value => {
                let source = match value {
                    Expression::ObjectExpression(object) => {
                        let source = (false, Binding::Literal(object.span().start));
                        self.record_properties(&source, object, false);
                        source
                    }
                    _ => {
                        let Some(read) = Read::of(value) else {
                            // A read or invocation without a projectable source
                            // can supply a fragment or an entire holder.
                            if matches!(
                                value,
                                Expression::StaticMemberExpression(_)
                                    | Expression::ComputedMemberExpression(_)
                                    | Expression::ChainExpression(_)
                                    | Expression::CallExpression(_)
                                    | Expression::NewExpression(_)
                                    | Expression::AwaitExpression(_)
                                    | Expression::YieldExpression(_)
                                    | Expression::AssignmentExpression(_)
                            ) {
                                if let Some(read) = Read::base(value) {
                                    self.links.push((self.bindings.key(&read).1, key.1.clone()));
                                }
                                self.bindings.opaque.insert(key.clone());
                            }
                            return;
                        };
                        self.bindings.key(&read)
                    }
                };
                self.bindings
                    .aliases
                    .entry(key.clone())
                    .or_default()
                    .push(source);
            }
        }
    }

    fn record_elements(&mut self, key: &Key, array: &oxc_ast::ast::ArrayExpression<'_>) {
        let mut fields = Vec::new();
        for (index, item) in array.elements.iter().enumerate() {
            if let Some(value) = item.as_expression() {
                let name = index.to_string();
                self.record((key.0, key.1.clone().property(&name)), value);
                fields.push(Field::Named(name, false));
            } else if matches!(item, oxc_ast::ast::ArrayExpressionElement::SpreadElement(_)) {
                // The remaining positions depend on the spread length.
                fields.push(Field::Spread(None));
                break;
            }
        }
        self.bindings.objects.insert(key.clone(), fields);
    }

    /// Each property of an object literal as a binding of its own. An imported
    /// name that a later spread may replace counts as a fragment where a tag may
    /// write it into the text, because what it holds is not known.
    pub(super) fn record_properties(
        &mut self,
        key: &Key,
        object: &ObjectExpression<'_>,
        replaceable: bool,
    ) {
        let mut fields = Vec::new();
        for (index, property) in object.properties.iter().enumerate() {
            let ObjectPropertyKind::ObjectProperty(property) = property else {
                if let ObjectPropertyKind::SpreadProperty(spread) = property {
                    let source = match unwrap_ts_wrappers(&spread.argument) {
                        Expression::ObjectExpression(inner) => {
                            let source = (false, Binding::Literal(inner.span().start));
                            self.record_properties(&source, inner, false);
                            Some(source)
                        }
                        other => Read::of(other).map(|read| self.bindings.key(&read)),
                    };
                    fields.push(Field::Spread(source));
                } else if let ObjectPropertyKind::MethodProperty(method) = property {
                    // Evaluating an accessor can produce a fragment. A static
                    // name limits uncertainty to this property.
                    if let Some(name) = property_key_name(&method.key) {
                        fields.push(Field::Named(name.to_string(), false));
                        let field = key.1.clone().property(&name);
                        if method.kind == oxc_ast::ast::ObjectMethodKind::Method {
                            self.bindings
                                .setter_parameters(field.clone(), &method.value.params);
                        }
                        self.bindings.opaque.insert((key.0, field));
                    } else {
                        fields.push(Field::Spread(None));
                    }
                }
                continue;
            };
            let Some(name) = property_key_name(&property.key) else {
                // Like an unknown spread, a dynamic key can supply or replace
                // any property except one written later in the literal.
                self.possible_source(key, &property.value);
                fields.push(Field::Spread(None));
                continue;
            };
            if name == "__proto__" && !property.shorthand && !property.key.is_computed() {
                // Inherited fields are unknown, but every own field wins,
                // including those written before the prototype initializer.
                self.possible_source(key, &property.value);
                fields.insert(0, Field::Spread(None));
                continue;
            }
            let plain = super::super::lexical::plain_initializer(&property.value);
            fields.push(Field::Named(name.to_string(), plain));
            let key = (key.0, key.1.clone().property(&name));
            let replaceable = replaceable || may_be_replaced(object, index);
            match unwrap_ts_wrappers(&property.value) {
                Expression::ObjectExpression(inner) => {
                    self.record_properties(&key, inner, replaceable);
                }
                value
                    if replaceable
                        && self.tags.writes_fragments()
                        && self.bindings.is_imported(value) =>
                {
                    self.bindings.keys.insert(key);
                }
                value => self.record(key, value),
            }
        }
        // Separate object initializers are alternatives, never one literal
        // whose later fields overwrite earlier fields.
        if self.bindings.objects.insert(key.clone(), fields).is_some() {
            self.bindings.opaque.insert(key.clone());
        }
    }

    // A function alias forwards both a fragment and any object containing one.
    pub(super) fn alias_function(&mut self, binding: Binding, source: Key) {
        let target = (true, binding);
        self.dependents
            .entry(source.clone())
            .or_default()
            .push(target.clone());
        self.bindings
            .aliases
            .entry(target)
            .or_default()
            .push(source);
    }

    pub(super) fn function_key(&mut self, function: &Function<'_>) -> Option<Key> {
        if function.r#async || function.generator {
            return None;
        }
        let assigned = self.helper_names.get(&function.span.start).cloned();
        let Some(id) = &function.id else {
            return assigned.map(|binding| (true, binding));
        };
        let own = (true, self.bindings.declaration(id.span.start));
        if let Some(binding) = assigned {
            self.alias_function(binding, own.clone());
        }
        Some(own)
    }
}
