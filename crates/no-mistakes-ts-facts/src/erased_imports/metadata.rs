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
    let paired = class
        .body
        .body
        .iter()
        .filter_map(|item| {
            let ClassElement::MethodDefinition(method) = item else {
                return None;
            };
            if method.decorators.is_empty()
                && method
                    .value
                    .params
                    .items
                    .iter()
                    .all(|p| p.decorators.is_empty())
            {
                return None;
            }
            accessor(method)
        })
        .collect::<BTreeSet<_>>();
    for item in &class.body.body {
        match item {
            ClassElement::MethodDefinition(method) => {
                let params = &method.value.params.items;
                let rest = method.value.params.rest.as_deref();
                let constructor = method.kind == MethodDefinitionKind::Constructor;
                if (!constructor || class.decorators.is_empty())
                    && method.decorators.is_empty()
                    && !accessor(method).is_some_and(|key| paired.contains(&key))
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

// Accessor metadata can use the annotation from the other half of the pair.
fn accessor(method: &oxc_ast::ast::MethodDefinition<'_>) -> Option<(bool, String)> {
    if !matches!(
        method.kind,
        MethodDefinitionKind::Get | MethodDefinitionKind::Set
    ) {
        return None;
    }
    Some((
        method.r#static,
        method.key.static_name()?.as_str()?.to_owned(),
    ))
}

fn record(annotation: Option<&TSTypeAnnotation<'_>>, names: &mut Names) {
    if let Some(annotation) = annotation {
        record_type(&annotation.type_annotation, names);
    }
}

fn record_type(ty: &TSType<'_>, names: &mut Names) {
    let Some((reference, nullable)) = serialized_reference(ty) else {
        return;
    };
    let target = if nullable {
        &mut names.nullable
    } else {
        &mut names.direct
    };
    if let Some(ident) = reference.type_name.get_identifier_reference() {
        target.insert(ident.name.to_string());
    }
}

// TypeScript skips never in unions and unknown in intersections. Null and
// undefined are skipped only when strict null checking is off.
fn serialized_reference<'a, 'b>(
    ty: &'a TSType<'b>,
) -> Option<(&'a oxc_ast::ast::TSTypeReference<'b>, bool)> {
    match ty.without_parenthesized() {
        TSType::TSTypeReference(reference) => Some((reference, false)),
        TSType::TSUnionType(group) => combined(&group.types, true),
        TSType::TSIntersectionType(group) => combined(&group.types, false),
        TSType::TSConditionalType(branch) => {
            combined([&branch.true_type, &branch.false_type], true)
        }
        _ => None,
    }
}

fn combined<'a, 'b: 'a>(
    types: impl IntoIterator<Item = &'a TSType<'b>>,
    union: bool,
) -> Option<(&'a oxc_ast::ast::TSTypeReference<'b>, bool)> {
    let mut reference: Option<&oxc_ast::ast::TSTypeReference<'_>> = None;
    let mut nullable = false;
    for member in types {
        match member.without_parenthesized() {
            TSType::TSNeverKeyword(_) if union => continue,
            TSType::TSUnknownKeyword(_) if !union => continue,
            TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_) => nullable = true,
            other => {
                let (name, conditional) = serialized_reference(other)?;
                if reference
                    .is_some_and(|prior| prior.type_name.to_string() != name.type_name.to_string())
                {
                    return None;
                }
                reference = Some(name);
                nullable |= conditional;
            }
        }
    }
    Some((reference?, nullable))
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
