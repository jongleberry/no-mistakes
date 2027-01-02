use super::super::Signature;
use super::{annotation, Type};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{Class, ClassElement, MethodDefinitionKind, TSSignature};

fn property_type(optional: bool, ty: Type) -> Type {
    if optional {
        Type::Optional(Box::new(ty))
    } else {
        ty
    }
}

pub(in crate::embedded::receiver_types) fn object(members: &[TSSignature<'_>]) -> Type {
    let mut indexed = false;
    let mut fields = std::collections::BTreeMap::new();
    for member in members {
        indexed |= matches!(member, TSSignature::TSIndexSignature(_));
        match member {
            TSSignature::TSPropertySignature(property) => {
                if property.key.is_computed() {
                    continue;
                }
                if let (Some(key), Some(ty)) =
                    (property_key_name(&property.key), &property.type_annotation)
                {
                    let ty = annotation(&ty.type_annotation);
                    fields.insert(key.to_string(), property_type(property.optional, ty));
                }
            }
            TSSignature::TSMethodSignature(method) if !method.key.is_computed() => {
                if let Some(key) = property_key_name(&method.key) {
                    let params = &method.params;
                    let returned = returned(method.type_parameters.is_some(), &method.return_type);
                    method_overload(
                        &mut fields,
                        key.to_string(),
                        Signature::new(params, returned),
                    );
                }
            }
            _ => {}
        }
    }
    Type::Object(
        fields,
        indexed,
        Vec::new(),
        members
            .iter()
            .any(|m| matches!(m, TSSignature::TSCallSignatureDeclaration(_))),
    )
}

/// Instance methods and typed properties of a class declaration.
pub(in crate::embedded::receiver_types) fn class_object(class: &Class<'_>) -> Type {
    let mut fields = std::collections::BTreeMap::new();
    for element in &class.body.body {
        match element {
            ClassElement::MethodDefinition(method)
                if !method.r#static
                    && method.kind == MethodDefinitionKind::Method
                    && !method.key.is_computed() =>
            {
                if let Some(key) = property_key_name(&method.key) {
                    let params = &method.value.params;
                    let generic = method.value.type_parameters.is_some();
                    let returned = returned(generic, &method.value.return_type);
                    method_overload(
                        &mut fields,
                        key.to_string(),
                        Signature::new(params, returned),
                    );
                }
            }
            ClassElement::PropertyDefinition(property)
                if !property.r#static && !property.key.is_computed() =>
            {
                if let (Some(key), Some(ty)) =
                    (property_key_name(&property.key), &property.type_annotation)
                {
                    let ty = annotation(&ty.type_annotation);
                    fields.insert(key.to_string(), property_type(property.optional, ty));
                }
            }
            _ => {}
        }
    }
    Type::Object(fields, false, Vec::new(), false)
}

fn method_overload(
    fields: &mut std::collections::BTreeMap<String, Type>,
    key: String,
    returned: Signature,
) {
    match fields
        .entry(key)
        .or_insert_with(|| Type::Method(Vec::new()))
    {
        Type::Method(returns) => returns.push(returned),
        other => *other = Type::Method(vec![returned]),
    }
}

/// Declarations of one interface merge, and a method declared in both keeps every overload.
pub(in crate::embedded::receiver_types) fn merge_fields(
    into: &mut std::collections::BTreeMap<String, Type>,
    previous: std::collections::BTreeMap<String, Type>,
) {
    for (key, value) in previous {
        match (into.get_mut(&key), value) {
            (Some(Type::Method(returns)), Type::Method(earlier)) => returns.extend(earlier),
            (_, value) => {
                into.insert(key, value);
            }
        }
    }
}

/// A generic method's return may name its own type parameter, which can shadow an imported executor type.
fn returned(
    generic: bool,
    declared: &Option<oxc_allocator::Box<'_, oxc_ast::ast::TSTypeAnnotation<'_>>>,
) -> Type {
    match declared {
        _ if generic => Type::Generic("generic method"),
        Some(ret) => annotation(&ret.type_annotation),
        None => Type::Gap("undeclared return type"),
    }
}
