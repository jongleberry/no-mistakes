use super::Type;
mod object;
pub(super) use object::{class_object, merge_fields, object};
use oxc_ast::ast::{TSType, TSTypeName};

/// The members of a union that can receive a call. A nullish member means the
/// value can be absent; proof context decides whether a fallback, a matching
/// truthiness guard, a direct member call, or an optional call allows it.
fn receivers(members: &[TSType<'_>]) -> Type {
    let absent = members.iter().any(|ty| super::is_nullish(ty));
    let mut types: Vec<_> = members
        .iter()
        .filter(|ty| !super::is_nullish(ty))
        .map(annotation)
        .collect();
    let ty = match types.len() {
        0 => Type::Gap("not a configured executor"),
        1 => types.remove(0),
        _ => Type::Union(types),
    };
    if absent {
        Type::Optional(Box::new(ty))
    } else {
        ty
    }
}

pub(super) fn annotation(ty: &TSType<'_>) -> Type {
    if let Some(parts) = crate::executor_types::parts(ty) {
        return match parts {
            [inner] if matches!(ty, TSType::TSTypeReference(_)) => {
                Type::Readonly(Box::new(annotation(inner)))
            }
            [inner] => annotation(inner),
            _ => Type::Intersection(parts.iter().map(annotation).collect()),
        };
    }
    match ty {
        TSType::TSFunctionType(f) if f.type_parameters.is_none() => {
            function(&f.params, annotation(&f.return_type.type_annotation))
        }
        TSType::TSAnyKeyword(_) => Type::Gap("any"),
        TSType::TSUnknownKeyword(_) => Type::Gap("unknown"),
        TSType::TSTypeLiteral(literal) => object(&literal.members),
        TSType::TSUnionType(union) => receivers(&union.types),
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
            TSTypeName::IdentifierReference(name) => Type::Applied(name.name.to_string()),
            _ => Type::Generic("generic or qualified type"),
        },
        _ => Type::Gap("not a configured executor"),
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
