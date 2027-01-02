use super::{
    line_number, record, text, Expression, GetSpan, Helpers, LiteralSet, Member, ObjectPropertyKind,
};
use oxc_ast::ast::ArrayExpressionElement;

pub(super) fn read(
    source: &str,
    name: &str,
    value: Option<&Expression<'_>>,
    helpers: &Helpers,
    set: &mut LiteralSet,
) {
    let Some(Expression::ObjectExpression(object)) = value else {
        return reject(set, set.line, "expected an object literal");
    };
    let mut selected = None;
    for entry in &object.properties {
        let line = line_number(source, entry.span().start);
        let ObjectPropertyKind::ObjectProperty(field) = entry else {
            return reject(
                set,
                line,
                "object spread or method may replace the selected key",
            );
        };
        if field.key.is_computed() {
            return reject(
                set,
                line,
                "computed object key may replace the selected key",
            );
        }
        if field
            .key
            .static_name()
            .and_then(|key| key.as_str().map(|s| s == name))
            == Some(true)
            && selected.replace(field).is_some()
        {
            return reject(set, line, "duplicate array property");
        }
    }
    let Some(field) = selected else {
        return reject(set, set.line, "array property not found");
    };
    set.line = line_number(source, field.span.start);
    let Expression::ArrayExpression(array) = helpers.unwrap(&field.value) else {
        return reject(set, set.line, "property value is not an array literal");
    };
    for element in &array.elements {
        let member = match element
            .as_expression()
            .map(Expression::get_inner_expression)
        {
            Some(Expression::StringLiteral(literal)) => text(literal.value.as_str()),
            Some(Expression::TemplateLiteral(template)) => super::template_text(template),
            _ => Member::Unknown,
        };
        if matches!(member, Member::Unknown) {
            let reason = if matches!(element, ArrayExpressionElement::SpreadElement(_)) {
                "array spread has unknown elements"
            } else {
                "expected a literal string array element"
            };
            return reject(set, line_number(source, element.span().start), reason);
        }
        record(source, element.span(), member, set);
    }
}

fn reject(set: &mut LiteralSet, line: usize, reason: &'static str) {
    set.property_error = Some(reason);
    set.unsupported.insert(line);
}
