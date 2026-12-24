use super::Type;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{Class, ClassElement, MethodDefinitionKind, TSSignature, TSType, TSTypeName};

/// The members of a union that can receive a call. A call on `null`, `undefined`
/// or `void` throws or is skipped, so `T | null` is read like `T`.
fn receivers(members: &[TSType<'_>]) -> Type {
    let mut types: Vec<_> = members
        .iter()
        .filter(|ty| !is_nullish(ty))
        .map(annotation)
        .collect();
    match types.len() {
        0 => Type::Gap("not a configured executor"),
        1 => types.remove(0),
        _ => Type::Union(types),
    }
}

fn is_nullish(ty: &TSType<'_>) -> bool {
    match ty {
        TSType::TSNullKeyword(_) | TSType::TSUndefinedKeyword(_) | TSType::TSVoidKeyword(_) => true,
        TSType::TSParenthesizedType(inner) => is_nullish(&inner.type_annotation),
        TSType::TSUnionType(union) => union.types.iter().all(is_nullish),
        _ => false,
    }
}

pub(super) fn annotation(ty: &TSType<'_>) -> Type {
    match ty {
        TSType::TSFunctionType(f) if f.type_parameters.is_none() => {
            function(&f.params, annotation(&f.return_type.type_annotation))
        }
        TSType::TSAnyKeyword(_) => Type::Gap("any"),
        TSType::TSUnknownKeyword(_) => Type::Gap("unknown"),
        TSType::TSParenthesizedType(inner) => annotation(&inner.type_annotation),
        TSType::TSTypeLiteral(literal) => object(&literal.members),
        TSType::TSUnionType(union) => receivers(&union.types),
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
                    let returned = returned(method.type_parameters.is_some(), &method.return_type);
                    method_overload(&mut fields, key.to_string(), returned);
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
                    let generic = method.value.type_parameters.is_some();
                    let returned = returned(generic, &method.value.return_type);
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
    Type::Object(fields, false, Vec::new(), false)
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

/// Declarations of one interface merge, and a method declared in both keeps every overload.
pub(super) fn merge_fields(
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

pub(super) fn function(params: &oxc_ast::ast::FormalParameters<'_>, result: Type) -> Type {
    let args = params
        .items
        .iter()
        .map(|param| {
            param
                .type_annotation
                .as_ref()
                .map_or(Type::Gap("untyped parameter"), |ty| {
                    annotation(&ty.type_annotation)
                })
        })
        .collect();
    Type::Function(args, Box::new(result))
}

pub(super) fn signature(f: &oxc_ast::ast::Function<'_>, overloaded: bool) -> Type {
    let result = f
        .return_type
        .as_ref()
        .map_or(Type::Gap("undeclared return type"), |ty| {
            annotation(&ty.type_annotation)
        });
    if overloaded {
        Type::Gap("overloaded function")
    } else if f.type_parameters.is_some() {
        Type::Generic("generic function")
    } else {
        function(&f.params, result)
    }
}
