use super::{
    cooked_property_key_name, unwrap_ts_wrappers, ArrayExpression, ArrayExpressionElement, Domains,
    Expression, FxHashSet, ObjectPropertyKind, Row, Rows,
};

// Assertions erase at runtime but may widen the type of a spread, a row,
// or a single field. Keep the runtime value and revoke only type evidence.
fn runtime<'a>(expr: &'a Expression<'a>, exact: &mut bool) -> &'a Expression<'a> {
    let value = unwrap_ts_wrappers(expr);
    let (preserved, _) = super::super::relation::unwrap_const_preserving(expr);
    *exact &= std::ptr::eq(value, preserved);
    value
}
// A contextual object type interrupts the array's const context. The
// row or a field can restore it with its own literal assertion.
fn contextual(mut row: &Expression<'_>) -> bool {
    while let Expression::ParenthesizedExpression(inner) = row {
        row = &inner.expression;
    }
    matches!(row, Expression::TSSatisfiesExpression(_))
        && !super::super::relation::unwrap_const_preserving(row).1
}
pub(super) fn rows(
    array: &ArrayExpression<'_>,
    domains: &Domains,
) -> Option<(Rows, Option<FxHashSet<String>>)> {
    let mut widened = FxHashSet::default();
    let mut exact_elements = true;
    let mut rows = Rows {
        items: vec![],
        count: 0,
    };
    for element in &array.elements {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            let Expression::Identifier(id) = runtime(&spread.argument, &mut exact_elements) else {
                return None;
            };
            if let Some(fields) = domains.widened_fields.get(id.name.as_str()) {
                widened.extend(fields.iter().cloned());
            } else {
                exact_elements = false;
            }
            let source = domains.arrays.get(id.name.as_str())?;
            rows.count = rows.count.saturating_add(source.count);
            if rows.count <= 64 {
                rows.items.extend_from_slice(&source.items);
            }
            continue;
        }
        let expression = element.as_expression()?;
        let row = match runtime(expression, &mut exact_elements) {
            Expression::StringLiteral(s) => {
                Row::from_iter([(String::new(), s.value.as_str()?.to_owned())])
            }
            Expression::ObjectExpression(o) => {
                let contextual = contextual(expression);
                let mut row = Row::default();
                for property in &o.properties {
                    let ObjectPropertyKind::ObjectProperty(p) = property else {
                        return None;
                    };
                    let mut exact_field =
                        !contextual || super::super::relation::unwrap_const_preserving(&p.value).1;
                    let Expression::StringLiteral(value) = runtime(&p.value, &mut exact_field)
                    else {
                        return None;
                    };
                    let key = cooked_property_key_name(&p.key)?;
                    if p.key.is_computed() || key == "__proto__" || key.is_empty() {
                        return None;
                    }
                    if !exact_field {
                        widened.insert(key.to_string());
                    }
                    row.insert(key.to_string(), value.value.as_str()?.to_owned());
                }
                row
            }
            _ => return None,
        };
        rows.count = rows.count.saturating_add(1);
        // Literal rows cost at most the input size. Keep them for first-match
        // lookups, but never expand an oversized spread (possibly exponential).
        if rows.items.len() == rows.count - 1 {
            rows.items.push(row);
        }
    }
    (rows.count > 0).then_some((rows, exact_elements.then_some(widened)))
}
