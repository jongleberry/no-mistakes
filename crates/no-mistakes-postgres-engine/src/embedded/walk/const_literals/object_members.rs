//! Plain string members of a `const` object literal.

use super::{unpublished_sql_text, unwrap_ts_wrappers, Expression, Members, ObjectPropertyKind};
use no_mistakes_ts_facts::syntax_helpers::static_property_key_name;

#[rustfmt::skip]
pub(super) fn object_members(expr: &Expression<'_>) -> Option<Members> {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expr) else { return None };
    let mut members = Members::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else { return None };
        if property.key.is_computed() || property.shorthand  {
            return None;
        }
        let value = match unwrap_ts_wrappers(&property.value) {
            Expression::StringLiteral(literal) => no_mistakes_ts_facts::ast::js_literal(literal).into_owned(),
            Expression::TemplateLiteral(template) if template.expressions.is_empty() => unpublished_sql_text(&property.value)?,
            _ => return None,
        };
        members.insert(static_property_key_name(&property.key)?.to_string(), value);
    }
    Some(members)
}
