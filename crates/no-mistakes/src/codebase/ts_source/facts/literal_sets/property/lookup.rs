use super::{ModuleBindings, Result, ARRAY, REQUIRED, VARIANT};
use no_mistakes_rule_kernel::finite_set::ImportedField;
use oxc_ast::ast::{PropertyKey, TSSignature, TSType, TSTypeName, TSTypeOperatorOperator};

const UNIQUE: &str = "declare the required property in exactly one intersection member and use only statically known object types";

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
        if matches!(id.name.as_str(), "Array" | "ReadonlyArray")
            && !bindings.aliases.contains_key(id.name.as_str())
        {
            return Ok(ty.without_parenthesized());
        }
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

pub(super) fn element<'a>(
    ty: &'a TSType<'a>,
    bindings: &ModuleBindings<'a>,
) -> Result<&'a TSType<'a>> {
    let ty = resolve(ty, bindings)?;
    match ty {
        TSType::TSArrayType(array) => Ok(&array.element_type),
        TSType::TSTypeOperatorType(op) if op.operator == TSTypeOperatorOperator::Readonly => {
            match op.type_annotation.without_parenthesized() {
                TSType::TSArrayType(array) => Ok(&array.element_type),
                _ => Err(ARRAY),
            }
        }
        // resolve leaves only unshadowed built-in array references.
        TSType::TSTypeReference(reference) => {
            match reference
                .type_arguments
                .as_ref()
                .ok_or(REQUIRED)?
                .params
                .as_slice()
            {
                [item] => Ok(item),
                _ => Err(REQUIRED),
            }
        }
        _ => Err(ARRAY),
    }
}

pub(super) fn field<'a>(
    ty: &'a TSType<'a>,
    name: &str,
    bindings: &ModuleBindings<'a>,
    allow_optional: bool,
    offset: &mut u32,
    exclusions: &mut Vec<ImportedField>,
) -> Result<&'a TSType<'a>> {
    let mut pending = vec![ty];
    let mut seen = std::collections::BTreeSet::new();
    let mut found = None;
    while let Some(item) = pending.pop() {
        if !seen.is_empty() {
            if let Some(import) = bindings.imported_member(item, name)? {
                exclusions.push(import);
                continue;
            }
        }
        match resolve(item, bindings)? {
            TSType::TSTypeLiteral(object) => {
                members(&object.members, name, allow_optional, offset, &mut found)?;
            }
            TSType::TSIntersectionType(group) => {
                // Re-expanding an intersection can duplicate a definition or cycle.
                if !seen.insert(group.span.start) {
                    return Err(UNIQUE);
                }
                // The first declaration owns the diagnostic, even on duplicates.
                pending.extend(group.types.iter().rev());
            }
            TSType::TSUnionType(_) => return Err(VARIANT),
            TSType::TSArrayType(_) => return Err(ARRAY),
            _ => return Err(REQUIRED),
        }
    }
    let (start, ty) = found.ok_or(REQUIRED)?;
    *offset = start;
    Ok(ty)
}

// Direct declarations select only identifier properties. An intersection must
// also rule out other members that could narrow the selected field.
pub(super) fn direct<'a>(
    fields: &'a [TSSignature<'a>],
    name: &str,
    allow_optional: bool,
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
    if (field.optional && !allow_optional) || matches.next().is_some() {
        return Err(REQUIRED);
    }
    Ok(&field
        .type_annotation
        .as_ref()
        .ok_or(REQUIRED)?
        .type_annotation)
}

fn members<'a>(
    fields: &'a [TSSignature<'a>],
    name: &str,
    allow_optional: bool,
    offset: &mut u32,
    found: &mut Option<(u32, &'a TSType<'a>)>,
) -> Result<()> {
    let previous_member = found.is_some();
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
        if let Some((start, _)) = found {
            *offset = *start;
            return Err(if previous_member { UNIQUE } else { REQUIRED });
        }
        if field.optional && !allow_optional {
            *offset = field.span.start;
            return Err(REQUIRED);
        }
        let annotation = field.type_annotation.as_ref().ok_or(REQUIRED)?;
        *found = Some((field.span.start, &annotation.type_annotation));
    }
    Ok(())
}

// Traversal needs exactly one container. Never pick a branch from a
// union of different objects or arrays just because one is supported.
pub(super) fn present<'a>(ty: &'a TSType<'a>) -> Result<&'a TSType<'a>> {
    let TSType::TSUnionType(union) = ty.without_parenthesized() else {
        return Ok(ty);
    };
    let mut items = union
        .types
        .iter()
        .filter(|item| !matches!(item.without_parenthesized(), TSType::TSUndefinedKeyword(_)));
    let item = items.next().ok_or(REQUIRED)?;
    if items.next().is_some() {
        return Err(REQUIRED);
    }
    Ok(item)
}
