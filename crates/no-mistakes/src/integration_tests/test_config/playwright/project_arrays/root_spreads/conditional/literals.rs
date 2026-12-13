use super::source::{source, Scope};
use super::{Expression, ObjectPropertyKind};
use oxc_ast::ast::{ArrayExpression, ArrayExpressionElement, ObjectExpression, ObjectMethodKind};

pub(super) fn array_reads<'a>(
    array: &'a ArrayExpression<'a>,
    bindings: Option<Scope<'_, '_>>,
    pending: &mut Vec<&'a Expression<'a>>,
) -> bool {
    for element in &array.elements {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            // Iterating an opaque value can run a custom iterator.
            if !bindings.is_some_and(|map| {
                matches!(
                    source(&spread.argument, map),
                    Some(Expression::ArrayExpression(_))
                )
            }) {
                return false;
            }
            pending.push(&spread.argument);
            continue;
        }
        let Some(item) = element.as_expression() else {
            return false;
        };
        pending.push(item);
    }
    true
}

pub(super) fn object_reads<'a>(
    object: &'a ObjectExpression<'a>,
    bindings: Option<Scope<'_, '_>>,
    pending: &mut Vec<&'a Expression<'a>>,
) -> bool {
    for property in &object.properties {
        let field = match property {
            ObjectPropertyKind::ObjectProperty(field) => field,
            ObjectPropertyKind::SpreadProperty(spread) => {
                // Copying a getter executes it even when its result is unused.
                if !bindings.is_some_and(|map| plain_object(&spread.argument, map)) {
                    return false;
                }
                pending.push(&spread.argument);
                continue;
            }
            ObjectPropertyKind::MethodProperty(method)
                if bindings.is_some() && !method.key.is_computed() =>
            {
                continue
            }
            _ => return false,
        };
        if field.key.is_computed() {
            return false;
        }
        pending.push(&field.value);
    }
    true
}

fn plain_object(value: &Expression<'_>, bindings: Scope<'_, '_>) -> bool {
    let Some(Expression::ObjectExpression(object)) = source(value, bindings) else {
        return false;
    };
    object
        .properties
        .iter()
        .all(|property| !matches!(property, ObjectPropertyKind::MethodProperty(method) if method.kind == ObjectMethodKind::Get))
}
