use oxc_ast::ast::{Class, ClassElement, MethodDefinitionKind, TSType, TSTypeAnnotation};
use std::collections::BTreeSet;

/// Only signatures of decorated members and constructors can contribute a
/// runtime class name. Type arguments of containers are erased.
pub(super) fn collect(class: &Class<'_>, names: &mut BTreeSet<String>) {
    for item in &class.body.body {
        match item {
            ClassElement::MethodDefinition(method) => {
                let params = &method.value.params.items;
                let constructor = method.kind == MethodDefinitionKind::Constructor;
                if (!constructor || class.decorators.is_empty())
                    && method.decorators.is_empty()
                    && params.iter().all(|p| p.decorators.is_empty())
                {
                    continue;
                }
                for param in params {
                    record(param.type_annotation.as_deref(), names);
                }
                record(method.value.return_type.as_deref(), names);
            }
            ClassElement::PropertyDefinition(property) if !property.decorators.is_empty() => {
                record(property.type_annotation.as_deref(), names);
            }
            ClassElement::AccessorProperty(property) if !property.decorators.is_empty() => {
                record(property.type_annotation.as_deref(), names);
            }
            _ => {}
        }
    }
}

fn record(annotation: Option<&TSTypeAnnotation<'_>>, names: &mut BTreeSet<String>) {
    if let Some(annotation) = annotation {
        if let TSType::TSTypeReference(reference) = &annotation.type_annotation {
            if let Some(name) = reference.type_name.get_identifier_reference() {
                names.insert(name.name.to_string());
            }
        }
    }
}
