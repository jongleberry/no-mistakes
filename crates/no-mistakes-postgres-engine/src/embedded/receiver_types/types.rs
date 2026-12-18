use super::Type;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{Class, ClassElement, MethodDefinitionKind, TSSignature, TSType, TSTypeName};

pub(super) fn annotation(ty: &TSType<'_>) -> Type {
    match ty {
        TSType::TSAnyKeyword(_) => Type::Gap("any"),
        TSType::TSUnknownKeyword(_) => Type::Gap("unknown"),
        TSType::TSParenthesizedType(inner) => annotation(&inner.type_annotation),
        TSType::TSTypeLiteral(literal) => object(&literal.members),
        TSType::TSUnionType(union) => Type::Union(union.types.iter().map(annotation).collect()),
        TSType::TSIntersectionType(all) => {
            Type::Intersection(all.types.iter().map(annotation).collect())
        }
        TSType::TSTypeReference(reference) => match &reference.type_name {
            TSTypeName::IdentifierReference(name) if reference.type_arguments.is_none() => {
                Type::Name(name.name.to_string())
            }
            TSTypeName::IdentifierReference(name) if name.name == "Promise" => {
                match reference
                    .type_arguments
                    .as_ref()
                    .map(|args| args.params.as_slice())
                {
                    Some([only]) => Type::Promise(Box::new(annotation(only))),
                    _ => Type::Generic("generic or qualified type"),
                }
            }
            _ => Type::Generic("generic or qualified type"),
        },
        _ => Type::Gap("not a configured executor"),
    }
}

pub(super) fn object(members: &[TSSignature<'_>]) -> Type {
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
                    fields.insert(key.to_string(), annotation(&ty.type_annotation));
                }
            }
            TSSignature::TSMethodSignature(method) if !method.key.is_computed() => {
                if let Some(key) = property_key_name(&method.key) {
                    let returned = method
                        .return_type
                        .as_ref()
                        .map_or(Type::Gap("undeclared return type"), |ret| {
                            annotation(&ret.type_annotation)
                        });
                    method_overload(&mut fields, key.to_string(), returned);
                }
            }
            _ => {}
        }
    }
    Type::Object(fields, indexed, Vec::new())
}

/// Instance methods and typed properties of a class declaration.
pub(super) fn class_object(class: &Class<'_>) -> Type {
    let mut fields = std::collections::BTreeMap::new();
    for element in &class.body.body {
        match element {
            ClassElement::MethodDefinition(method)
                if !method.r#static
                    && method.kind == MethodDefinitionKind::Method
                    && !method.key.is_computed() =>
            {
                if let Some(key) = property_key_name(&method.key) {
                    let returned = method
                        .value
                        .return_type
                        .as_ref()
                        .map_or(Type::Gap("undeclared return type"), |ret| {
                            annotation(&ret.type_annotation)
                        });
                    method_overload(&mut fields, key.to_string(), returned);
                }
            }
            ClassElement::PropertyDefinition(property)
                if !property.r#static && !property.key.is_computed() =>
            {
                if let (Some(key), Some(ty)) =
                    (property_key_name(&property.key), &property.type_annotation)
                {
                    fields.insert(key.to_string(), annotation(&ty.type_annotation));
                }
            }
            _ => {}
        }
    }
    Type::Object(fields, false, Vec::new())
}

fn method_overload(
    fields: &mut std::collections::BTreeMap<String, Type>,
    key: String,
    returned: Type,
) {
    match fields
        .entry(key)
        .or_insert_with(|| Type::Method(Vec::new()))
    {
        Type::Method(returns) => returns.push(returned),
        other => *other = Type::Method(vec![returned]),
    }
}
