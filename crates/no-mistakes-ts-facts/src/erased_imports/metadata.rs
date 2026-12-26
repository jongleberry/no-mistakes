use oxc_ast::ast::{Class, ClassElement, MethodDefinitionKind, TSType, TSTypeAnnotation};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default)]
pub(super) struct Names {
    direct: BTreeSet<String>,
    nullable: BTreeSet<String>,
}

impl Names {
    pub(super) fn contains(&self, name: &str, emit: &super::EmitOptions) -> bool {
        self.direct.contains(name) || (!emit.strict_null_checks() && self.nullable.contains(name))
    }
}

/// Only signatures of decorated members and constructors can contribute a
/// runtime class name. Type arguments of containers are erased.
pub(super) fn collect(class: &Class<'_>, names: &mut Names) {
    for item in &class.body.body {
        match item {
            ClassElement::MethodDefinition(method) => {
                let params = &method.value.params.items;
                let rest = method.value.params.rest.as_deref();
                let constructor = method.kind == MethodDefinitionKind::Constructor;
                if (!constructor || class.decorators.is_empty())
                    && method.decorators.is_empty()
                    && rest.is_none_or(|p| p.decorators.is_empty())
                    && params.iter().all(|p| p.decorators.is_empty())
                {
                    continue;
                }
                for param in params {
                    record(param.type_annotation.as_deref(), names);
                }
                if let Some(ty) = rest.and_then(|p| p.type_annotation.as_deref()) {
                    record_rest(&ty.type_annotation, names);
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

fn record(annotation: Option<&TSTypeAnnotation<'_>>, names: &mut Names) {
    if let Some(annotation) = annotation {
        record_type(&annotation.type_annotation, names);
    }
}

fn record_type(ty: &TSType<'_>, names: &mut Names) {
    let (ty, target) = match ty.without_parenthesized() {
        TSType::TSUnionType(union) => {
            let mut remaining = union
                .types
                .iter()
                .map(TSType::without_parenthesized)
                .filter(|ty| {
                    !matches!(ty, TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_))
                });
            let Some(first) = remaining.next() else {
                return;
            };
            if remaining.next().is_some() {
                return;
            }
            (first, &mut names.nullable)
        }
        ty => (ty, &mut names.direct),
    };
    let TSType::TSTypeReference(reference) = ty else {
        return;
    };
    if let Some(ident) = reference.type_name.get_identifier_reference() {
        target.insert(ident.name.to_string());
    }
}

/// Metadata describes an individual rest argument, not the array container.
fn record_rest(ty: &TSType<'_>, names: &mut Names) {
    match ty.without_parenthesized() {
        TSType::TSArrayType(array) => record_type(&array.element_type, names),
        TSType::TSTypeReference(reference) => {
            if let Some(arguments) = &reference.type_arguments {
                if let [element] = arguments.params.as_slice() {
                    record_type(element, names);
                }
            }
        }
        _ => {}
    }
}
