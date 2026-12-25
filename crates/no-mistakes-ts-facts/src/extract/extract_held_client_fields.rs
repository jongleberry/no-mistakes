//! Instance fields of a class, and where its own methods read and write them.
//!
//! Value expressions drop `this`, so the held-client rule keeps a side table keyed by
//! call span: which receiver or argument of a call is `this.field` or `this.#field`.

use super::ImportCollector;
use crate::extract::{ValueExpression, ValueType};
use oxc_ast::ast::{
    BindingPattern, Class, ClassElement, Expression, FormalParameter, MethodDefinitionKind,
    PropertyKey, TSTypeAnnotation,
};
use oxc_ast_visit::Visit;

#[path = "extract_held_client_field_walk.rs"]
mod extract_held_client_field_walk;
use extract_held_client_field_walk::Members;

#[path = "extract_held_client_field_writes.rs"]
mod extract_held_client_field_writes;
use extract_held_client_field_writes::field_writes;

#[cfg(test)]
#[path = "extract_held_client_fields_tests.rs"]
mod tests;

/// What the rule needs to know about instance fields.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldClassFacts {
    pub fields: Vec<HeldClassField>,
    /// Call spans whose receiver or arguments are fields of the current instance.
    pub calls: rustc_hash::FxHashMap<(u32, u32), HeldFieldCall>,
    pub writes: Vec<HeldFieldWrite>,
}

/// One piece of evidence about what a field of a class holds. A field may have several.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldClassField {
    pub class: u32,
    pub name: String,
    /// The declared type, or the type of the constructor parameter assigned to it.
    pub type_name: Option<String>,
    /// Span of a `new X()` assigned to the field.
    pub constructed: Option<(u32, u32)>,
    /// Any other initializer or constructor assignment.
    pub value: Option<ValueExpression>,
}

/// A read of a field, such as `this.pool`, at its position. A `const` that copies the
/// field keeps the position of the copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldFieldRead {
    pub name: String,
    pub at: u32,
}

/// The parts of one call that are fields of the current instance.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldFieldCall {
    pub class: u32,
    pub receiver: Option<HeldFieldRead>,
    pub arguments: Vec<(usize, HeldFieldRead)>,
}

/// A place that may put another value in a field: an assignment, or a call of a method
/// that assigns it. It counts from `offset`, its end, to `until`, the end of the method.
/// In a constructor, a plain assignment of a fixed value, such as a module pool, is not
/// such a place: it is what the field starts with. A `new X()`, a value that a caller
/// chooses, a value that reads a local of the constructor, a destructuring assignment
/// and a call of a method that assigns the field are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldFieldWrite {
    pub class: u32,
    pub name: String,
    pub offset: u32,
    pub until: u32,
}

impl ImportCollector {
    pub(super) fn note_held_client_class(&mut self, class: &Class<'_>) {
        if !self.value_flow.held_client.enabled {
            return;
        }
        let id = class.span.start;
        let mut methods = Vec::new();
        for element in &class.body.body {
            match element {
                ClassElement::PropertyDefinition(property) if !property.r#static => {
                    let Some(name) = field_name(&property.key) else {
                        continue;
                    };
                    let type_name = self.field_type(property.type_annotation.as_deref());
                    self.note_field(id, name.clone(), type_name, property.value.as_ref());
                    if let Some(Expression::ArrowFunctionExpression(arrow)) = &property.value {
                        let mut members = Members::new(self, id, false);
                        members.visit_arrow_function_expression(arrow);
                        methods.push(members.finish(name, arrow.span.end));
                    }
                }
                ClassElement::MethodDefinition(method) if !method.r#static => {
                    let constructor = method.kind == MethodDefinitionKind::Constructor;
                    if constructor {
                        for param in &method.value.params.items {
                            self.note_parameter_property(id, param);
                        }
                    }
                    let mut members = Members::new(self, id, constructor);
                    if constructor {
                        members.parameters(&method.value.params.items);
                    }
                    members.method(&method.value);
                    let name = field_name(&method.key).unwrap_or_default();
                    methods.push(members.finish(name, method.value.span.end));
                }
                _ => {}
            }
        }
        let writes = field_writes(id, &methods);
        self.value_flow.held_client.class.writes.extend(writes);
    }

    pub(super) fn field_type(&self, annotation: Option<&TSTypeAnnotation<'_>>) -> Option<String> {
        match self.annotation_shape(&annotation?.type_annotation) {
            ValueType::Reference(name) => Some(name),
            _ => None,
        }
    }

    /// `constructor(private readonly pool: Pool)` declares and assigns the field.
    fn note_parameter_property(&mut self, class: u32, param: &FormalParameter<'_>) {
        if param.accessibility.is_none() && !param.readonly && !param.r#override {
            return;
        }
        let Some(name) = param.pattern.get_binding_identifier() else {
            return;
        };
        let type_name = self.field_type(param.type_annotation.as_deref());
        self.note_field(class, name.name.to_string(), type_name, None);
    }

    pub(super) fn note_field(
        &mut self,
        class: u32,
        name: String,
        type_name: Option<String>,
        init: Option<&Expression<'_>>,
    ) {
        let init = init.map(crate::syntax_helpers::unwrap_ts_wrappers);
        let constructed = match init {
            Some(Expression::NewExpression(new)) => Some((new.span.start, new.span.end)),
            _ => None,
        };
        let value = init
            .map(|expression| self.value_expression(expression))
            .filter(|value| !matches!(value, ValueExpression::Unknown));
        if type_name.is_some() || constructed.is_some() || value.is_some() {
            self.value_flow
                .held_client
                .class
                .fields
                .push(HeldClassField {
                    class,
                    name,
                    type_name,
                    constructed,
                    value,
                });
        }
    }
}

impl Members<'_> {
    pub(super) fn parameters(&mut self, parameters: &[FormalParameter<'_>]) {
        for param in parameters {
            if let Some(name) = parameter_name(&param.pattern) {
                let type_name = self.collector.field_type(param.type_annotation.as_deref());
                self.parameters.push((name, type_name));
            }
        }
    }
}

fn field_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(identifier) => Some(identifier.name.to_string()),
        PropertyKey::PrivateIdentifier(identifier) => Some(format!("#{}", identifier.name)),
        _ => None,
    }
}

/// The binding name of a plain parameter.
pub(super) fn parameter_name(pattern: &BindingPattern<'_>) -> Option<String> {
    pattern
        .get_binding_identifier()
        .map(|identifier| identifier.name.to_string())
}
