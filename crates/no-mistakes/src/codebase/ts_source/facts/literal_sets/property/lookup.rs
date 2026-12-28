use super::{ModuleBindings, Result, ARRAY, REQUIRED, VARIANT};
use oxc_ast::ast::{PropertyKey, TSSignature, TSType, TSTypeName};

const UNIQUE: &str = "declare the required property in exactly one intersection member and use only statically known object types";
type Field<'a> = Option<(u32, &'a TSType<'a>)>;

pub(super) fn resolve<'a>(
    mut ty: &'a TSType<'a>,
    bindings: &ModuleBindings<'a>,
) -> Result<&'a TSType<'a>> {
    // A longer alias chain necessarily revisits a binding.
    for _ in 0..=bindings.aliases.len() {
        let TSType::TSTypeReference(reference) = ty.without_parenthesized() else {
            return Ok(ty.without_parenthesized());
        };
        let TSTypeName::IdentifierReference(id) = &reference.type_name else {
            return Err(REQUIRED);
        };
        if reference.type_arguments.is_some() {
            return Err(REQUIRED);
        }
        ty = bindings
            .aliases
            .get(id.name.as_str())
            .copied()
            .flatten()
            .ok_or(REQUIRED)?;
    }
    Err(REQUIRED)
}

pub(super) fn field<'a>(
    ty: &'a TSType<'a>,
    name: &str,
    bindings: &ModuleBindings<'a>,
) -> Result<Field<'a>> {
    let mut pending = vec![ty];
    let mut seen = std::collections::BTreeSet::new();
    let mut found = None;
    while let Some(item) = pending.pop() {
        match resolve(item, bindings)? {
            TSType::TSTypeLiteral(object) => {
                if let Some(value) = members(&object.members, name)? {
                    if found.replace(value).is_some() {
                        return Err(UNIQUE);
                    }
                }
            }
            TSType::TSIntersectionType(group) => {
                // Re-expanding an intersection can duplicate a definition or cycle.
                if !seen.insert(group.span.start) {
                    return Err(UNIQUE);
                }
                pending.extend(&group.types);
            }
            TSType::TSUnionType(_) => return Err(VARIANT),
            TSType::TSArrayType(_) => return Err(ARRAY),
            _ => return Err(REQUIRED),
        }
    }
    Ok(found)
}

// Direct declarations select only identifier properties. An intersection must
// also rule out other members that could narrow the selected field.
pub(super) fn direct<'a>(
    fields: &'a [TSSignature<'a>],
    name: &str,
    offset: &mut u32,
) -> Result<&'a TSType<'a>> {
    let mut matches = fields.iter().filter_map(|member| {
        let TSSignature::TSPropertySignature(field) = member else {
            return None;
        };
        matches!(&field.key, PropertyKey::StaticIdentifier(id) if id.name == name).then_some(field)
    });
    let field = matches.next().ok_or(REQUIRED)?;
    *offset = field.span.start;
    if field.optional || matches.next().is_some() {
        return Err(REQUIRED);
    }
    Ok(&field
        .type_annotation
        .as_ref()
        .ok_or(REQUIRED)?
        .type_annotation)
}

fn members<'a>(fields: &'a [TSSignature<'a>], name: &str) -> Result<Field<'a>> {
    let mut found = None;
    for member in fields {
        let key = match member {
            TSSignature::TSPropertySignature(field) => &field.key,
            TSSignature::TSMethodSignature(method) => &method.key,
            TSSignature::TSIndexSignature(_) => return Err(REQUIRED),
            _ => continue,
        };
        if key.static_name().ok_or(REQUIRED)?.as_str() != Some(name) {
            continue;
        }
        let TSSignature::TSPropertySignature(field) = member else {
            return Err(REQUIRED);
        };
        if !matches!(key, PropertyKey::StaticIdentifier(_)) {
            return Err(REQUIRED);
        }
        if field.optional || found.is_some() {
            return Err(REQUIRED);
        }
        let annotation = field.type_annotation.as_ref().ok_or(REQUIRED)?;
        found = Some((field.span.start, &annotation.type_annotation));
    }
    Ok(found)
}
