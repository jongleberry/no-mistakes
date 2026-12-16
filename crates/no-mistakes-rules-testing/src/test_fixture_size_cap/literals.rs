use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpression, ArrayExpressionElement, Expression, ObjectExpression, ObjectPropertyKind,
    PropertyKey,
};
use oxc_span::Span;

pub(super) fn is_named_member(callee: &Expression, object: &str, property: &str) -> bool {
    member_names(callee).is_some_and(|(found_object, found_property)| {
        found_object == object && found_property == property
    })
}

pub(super) fn member_names<'a>(callee: &'a Expression<'a>) -> Option<(&'a str, &'a str)> {
    let Expression::StaticMemberExpression(member) = callee else {
        return None;
    };
    if member.optional {
        return None;
    }
    let Expression::Identifier(object) = &member.object else {
        return None;
    };
    Some((object.name.as_str(), member.property.name.as_str()))
}

pub(super) fn length_expression<'a>(
    object: &'a ObjectExpression<'a>,
) -> Option<&'a Expression<'a>> {
    let mut length = None;
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(property) => match length_key(&property.key) {
                LengthKey::Other => {}
                LengthKey::Dynamic => length = None,
                LengthKey::Named => {
                    length = Some(unwrap_ts_wrappers(&property.value));
                }
            },
            ObjectPropertyKind::MethodProperty(property) => match length_key(&property.key) {
                LengthKey::Other => {}
                LengthKey::Dynamic | LengthKey::Named => length = None,
            },
            // A spread can replace `length` at runtime.
            ObjectPropertyKind::SpreadProperty(_) => length = None,
        }
    }
    length
}

enum LengthKey {
    Named,
    Dynamic,
    Other,
}

fn length_key(key: &PropertyKey) -> LengthKey {
    match key {
        PropertyKey::StaticIdentifier(identifier) => named_length(identifier.name.as_str()),
        PropertyKey::StaticStringLiteral(literal) | PropertyKey::StringLiteral(literal)
            if literal.value == "length" =>
        {
            LengthKey::Named
        }
        PropertyKey::StaticStringLiteral(_)
        | PropertyKey::StringLiteral(_)
        | PropertyKey::StaticNumericLiteral(_)
        | PropertyKey::NumericLiteral(_)
        | PropertyKey::PrivateIdentifier(_) => LengthKey::Other,
        _ if key.is_computed() => LengthKey::Dynamic,
        _ => LengthKey::Other,
    }
}

fn named_length(name: &str) -> LengthKey {
    if name == "length" {
        LengthKey::Named
    } else {
        LengthKey::Other
    }
}

pub(super) fn numeric_list(array: &ArrayExpression) -> Vec<(f64, Span)> {
    let mut numbers = Vec::new();
    for element in &array.elements {
        let Some(expr) = element.as_expression() else {
            continue;
        };
        let Expression::NumericLiteral(literal) = unwrap_ts_wrappers(expr) else {
            continue;
        };
        numbers.push((literal.value, literal.span));
    }
    numbers
}

pub(super) fn count_oversized_table_cells(
    array: &ArrayExpression,
    mut is_oversized: impl FnMut(f64) -> bool,
) -> Option<usize> {
    let mut elements = present_cells(array).peekable();
    let first = unwrap_ts_wrappers(elements.peek()?.as_expression()?);
    if matches!(first, Expression::ArrayExpression(_)) {
        elements.try_fold(0, |count, element| {
            let Expression::ArrayExpression(row) = unwrap_ts_wrappers(element.as_expression()?)
            else {
                return None;
            };
            present_cells(row).try_fold(count, |count, cell| {
                count_cell(cell, &mut is_oversized, count)
            })
        })
    } else {
        elements.try_fold(0, |count, cell| count_cell(cell, &mut is_oversized, count))
    }
}

fn present_cells<'a>(
    array: &'a ArrayExpression<'a>,
) -> impl Iterator<Item = &'a ArrayExpressionElement<'a>> {
    array
        .elements
        .iter()
        .filter(|cell| !matches!(cell, ArrayExpressionElement::Elision(_)))
}

fn count_cell(
    element: &ArrayExpressionElement,
    is_oversized: &mut impl FnMut(f64) -> bool,
    count: usize,
) -> Option<usize> {
    let Expression::NumericLiteral(literal) = unwrap_ts_wrappers(element.as_expression()?) else {
        return None;
    };
    is_oversized(literal.value).then_some(count + 1)
}

pub(super) fn integer_cardinality(value: f64) -> Option<u64> {
    if !value.is_finite() || value < 0.0 || value.fract() != 0.0 || value > u64::MAX as f64 {
        return None;
    }
    Some(value as u64)
}
