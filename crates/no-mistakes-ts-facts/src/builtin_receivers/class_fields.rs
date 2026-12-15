//! Instance fields whose annotations name a built-in value.
//! `this.field` is that value only in instance methods, their arrows, and
//! instance field initializers. Nested functions and static methods rebind `this`.
use super::class_field_uses::Unproven;
use super::class_field_values::{self, FieldKind};
use super::names::Names;
use super::values;
use crate::fx::FxHashMap;
use oxc_ast::ast::{Class, ClassElement, Expression};

pub(super) struct ClassFrame {
    pub(super) fields: FxHashMap<String, FieldKind>,
    pub(super) allowed: Vec<u32>,
}

pub(super) fn fields(names: &Names, class: &Class<'_>) -> FxHashMap<String, FieldKind> {
    if class.heritage.is_some()
        || !class.decorators.is_empty()
        || class.body.body.iter().any(blocks_field_proof)
        || !class.body.body.iter().any(|element| {
            matches!(element, ClassElement::PropertyDefinition(property) if !property.r#static && property.type_annotation.is_some())
        })
    {
        return FxHashMap::default();
    }
    let mut recorded: FxHashMap<String, Option<FieldKind>> = FxHashMap::default();
    for element in &class.body.body {
        let ClassElement::PropertyDefinition(property) = element else {
            continue;
        };
        if property.r#static {
            continue;
        }
        let Some(name) = property
            .key
            .static_name()
            .and_then(|name| name.as_str().map(ToOwned::to_owned))
        else {
            continue;
        };
        let kind = property
            .type_annotation
            .as_ref()
            .zip(property.value.as_ref())
            .and_then(|(annotation, initializer)| {
                class_field_values::matching_kind(names, initializer, &annotation.type_annotation)
            });
        record(&mut recorded, &name, kind);
    }
    let mut fields: FxHashMap<_, _> = recorded
        .into_iter()
        .filter_map(|(name, kind)| kind.map(|kind| (name, kind)))
        .collect();
    if fields.is_empty() {
        return fields;
    }
    let Some(unproven) = Unproven::collect(class, &fields) else {
        return FxHashMap::default();
    };
    fields.retain(|name, _| !unproven.contains(name));
    fields
}

fn blocks_field_proof(element: &ClassElement<'_>) -> bool {
    element.computed()
        || match element {
            ClassElement::MethodDefinition(method) => {
                !method.r#static && !method.decorators.is_empty()
            }
            ClassElement::PropertyDefinition(property) => {
                !property.r#static && !property.decorators.is_empty()
            }
            ClassElement::AccessorProperty(accessor) => {
                !accessor.r#static && !accessor.decorators.is_empty()
            }
            ClassElement::StaticBlock(_) | ClassElement::TSIndexSignature(_) => false,
        }
}

/// `Some(None)` is a leaf built-in. `Some(Some(slots))` invokes those arguments.
pub(super) fn instance_callbacks(
    classes: &[ClassFrame],
    this_depth: u32,
    object: &Expression<'_>,
    method: &str,
) -> Option<Option<&'static [usize]>> {
    let Expression::StaticMemberExpression(member) = object.without_parentheses() else {
        return None;
    };
    if !matches!(
        member.object.without_parentheses(),
        Expression::ThisExpression(_)
    ) {
        return None;
    }
    let kind = field_kind(classes, this_depth, member.property.name.as_str())?;
    if !supports(kind, method) {
        return None;
    }
    Some(match kind {
        FieldKind::Array if values::ARRAY_CALLBACKS.contains(&method) => Some(&[0]),
        FieldKind::String if matches!(method, "replace" | "replaceAll") => Some(&[1]),
        _ => None,
    })
}

fn field_kind(classes: &[ClassFrame], depth: u32, name: &str) -> Option<FieldKind> {
    let frame = classes
        .iter()
        .rev()
        .find(|frame| frame.allowed.contains(&depth))?;
    frame.fields.get(name).copied()
}

fn supports(kind: FieldKind, method: &str) -> bool {
    if values::callback_name(method) {
        return match kind {
            FieldKind::Array => values::ARRAY_CALLBACKS.contains(&method),
            FieldKind::String => matches!(method, "replace" | "replaceAll"),
            _ => false,
        };
    }
    true
}

fn record(fields: &mut FxHashMap<String, Option<FieldKind>>, name: &str, kind: Option<FieldKind>) {
    match fields.get(name) {
        None => {
            fields.insert(name.to_owned(), kind);
        }
        Some(existing) if *existing == kind => {}
        Some(_) => {
            fields.insert(name.to_owned(), None);
        }
    }
}
