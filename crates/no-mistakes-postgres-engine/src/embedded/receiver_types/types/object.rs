use super::super::Signature;
use super::{annotation, Type};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{Class, ClassElement, Expression, MethodDefinitionKind, TSSignature};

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
    // Only extends supplies an implementation. An implements clause cannot
    // fill in a method when the superclass is unreadable.
    let mut bases = Vec::new();
    if let Some(base) = class
        .heritage
        .as_ref()
        .filter(|b| b.type_arguments.is_none())
    {
        if let Expression::Identifier(id) = &base.expression {
            bases.push(Type::Name(id.name.to_string()));
        }
    }
    for element in &class.body.body {
        if element.r#static() {
            continue;
        }
        if element.computed() {
            // An unknown instance key could hide any inherited method.
            bases.clear();
            continue;
        }
        let Some(key) = element.property_key().and_then(property_key_name) else {
            continue;
        };
        match element {
            ClassElement::MethodDefinition(method)
                if method.kind == MethodDefinitionKind::Method =>
            {
                let params = &method.value.params;
                let generic = method.value.type_parameters.is_some();
                let returned = returned(generic, &method.value.return_type);
                method_overload(
                    &mut fields,
                    key.into_owned(),
                    Signature::new(params, returned),
                );
                continue;
            }
            ClassElement::PropertyDefinition(property) => {
                if let Some(ty) = &property.type_annotation {
                    let ty = annotation(&ty.type_annotation);
                    fields.insert(key.into_owned(), property_type(property.optional, ty));
                    continue;
                }
            }
            _ => {}
        }
        // Accessors and untyped fields still shadow the superclass.
        if !bases.is_empty() {
            fields
                .entry(key.into_owned())
                .or_insert(Type::Gap("untyped class member"));
        }
    }
    Type::Object(fields, false, bases, false)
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
